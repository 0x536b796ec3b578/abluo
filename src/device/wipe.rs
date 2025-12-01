use rustix::fs::{CWD, Mode, OFlags, openat};
use std::{
    borrow::Cow,
    cmp::min,
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, id},
    thread::sleep,
    time::Duration,
};

use crate::{
    device::Information,
    error::{Error, Result},
    system::execute,
    ui::Ui,
};

/// Performs a full secure wipe:
/// 1. Opens an encrypted mapping with random key
/// 2. Writes zeros through the mapping
/// 3. Closes the mapping and clears headers
pub fn secure_wipe(ui: &Ui, device: &Information) -> Result<()> {
    ui.step(1, "Creating encrypted container...");
    let encrypted_container: PathBuf = create_encrypted_container(ui, device)?;

    ui.step(2, "Filling with zeros...");
    fill_with_zero(ui, &encrypted_container, device)?;

    ui.step(3, "Closing encrypted container...");
    execute("sync", &[])?;
    close_encrypted_container(ui, &encrypted_container)?;
    wipe_header(ui, device)?;

    Ok(())
}

/// Creates an ephemeral encrypted mapping (cryptsetup plain) backed by `/dev/urandom`.
fn create_encrypted_container(ui: &Ui, device: &Information) -> Result<PathBuf> {
    let mapper_name: String = format!("abluo_wipe_{}", id());

    ui.info(&format!(
        "  $ cryptsetup open --type plain --key-file /dev/urandom --sector-size {} {} {}",
        device.physical_block_size,
        device.path.display(),
        mapper_name
    ));

    execute(
        "cryptsetup",
        &[
            "open",
            "--type",
            "plain",
            "--key-file",
            "/dev/urandom",
            "--sector-size",
            &device.physical_block_size.to_string(),
            &device.path.to_string_lossy(),
            &mapper_name,
        ],
    )?;

    wait_for_mapper(&mapper_name)
}

/// Closes the temporary encrypted mapping.
fn close_encrypted_container(ui: &Ui, encrypted_container: &Path) -> Result<()> {
    ui.info(&format!(
        "  $ cryptsetup close {}",
        encrypted_container.display()
    ));

    execute(
        "cryptsetup",
        &["close", &encrypted_container.display().to_string()],
    )?;

    Ok(())
}

/// Wipes cryptsetup headers (if LUKS) and residual filesystem signatures.
fn wipe_header(ui: &Ui, device: &Information) -> Result<()> {
    if is_luks_device(device)? {
        ui.info(&format!(
            "  $ cryptsetup luksErase {}",
            &device.path.display().to_string()
        ));

        execute(
            "cryptsetup",
            &["luksErase", &device.path.display().to_string()],
        )?;

        ui.info(&format!(
            "  $ cryptsetup luksDump {}",
            &device.path.display().to_string()
        ));

        let output: Output = execute(
            "cryptsetup",
            &["luksDump", &device.path.display().to_string()],
        )?;
        let stdout: Cow<'_, str> = String::from_utf8_lossy(&output.stdout);

        if stdout.contains("Key Slot") && !stdout.contains("DISABLED") {
            println!("> Some keyslots might still appear active; verify manually.");
        }
    }

    ui.info(&format!(
        "  $ wipefs --all -force {}",
        &device.path.display().to_string()
    ));

    execute(
        "wipefs",
        &["--all", "--force", &device.path.display().to_string()],
    )?;

    Ok(())
}

/// Determines if a device contains a LUKS header.
fn is_luks_device(device: &Information) -> Result<bool> {
    let status = Command::new("cryptsetup")
        .args(["isLuks", &device.path.display().to_string()])
        .status()
        .map_err(|e| Error::ProgramExecution(format!("Failed to check LUKS header: {}", e)))?;

    Ok(status.success())
}

/// Waits for the /dev/mapper/<name> node to appear.
fn wait_for_mapper(mapper_name: &str) -> Result<PathBuf> {
    const MAX_RETRIES: usize = 8;
    const RETRY_DELAY: Duration = Duration::from_millis(150);

    let mapper_path: PathBuf = PathBuf::from("/dev/mapper").join(mapper_name);

    for _ in 0..MAX_RETRIES {
        if mapper_path.exists() {
            return Ok(mapper_path);
        }
        sleep(RETRY_DELAY);
    }

    Err(Error::DeviceNotFound(mapper_name.to_string()))
}

/// Fills the device with zeros using optimal buffer sizes and Direct I/O.
pub fn fill_with_zero(ui: &Ui, encrypted_container: &Path, device: &Information) -> Result<()> {
    ui.info(&format!(
        " $ dd if=/dev/zero of={} bs={} oflag=direct conv=fsync",
        encrypted_container.display(),
        device.optimal_block_size
    ));

    // 1. Open with O_DIRECT using rustix (safer wrapper than libc)
    let mut file = File::from(openat(
        CWD,
        encrypted_container,
        OFlags::WRONLY | OFlags::DIRECT | OFlags::DSYNC,
        Mode::empty(),
    )?);

    // 2. Use the full optimal block size
    let buffer_size = device.optimal_block_size;

    // 3. Create Aligned Buffer (Safe Rust)
    //    O_DIRECT requires the memory buffer to be aligned to the block size (usually 4096).
    let (mut raw_buffer, offset) = create_aligned_buffer(buffer_size, 4096);
    let buffer = &mut raw_buffer[offset..offset + buffer_size];

    let pb = ui.progress_bar(device.block_size);
    let mut written = 0u64;

    while written < device.block_size {
        let remaining = device.block_size - written;
        let to_write = min(buffer.len() as u64, remaining) as usize;

        file.write_all(&buffer[..to_write])?;
        written += to_write as u64;
        pb.set_position(written);
    }

    // 4. Final flush to ensure hardware buffers are empty
    file.sync_all()?;
    pb.finish_with_message("Done");

    Ok(())
}

/// Allocates a buffer that is guaranteed to be aligned to `align` bytes.
fn create_aligned_buffer(size: usize, align: usize) -> (Vec<u8>, usize) {
    // Allocate extra space to ensure we can find an aligned offset within the vector
    let raw_vec = vec![0u8; size + align];

    // Calculate alignment offset
    let address = raw_vec.as_ptr() as usize;
    let remainder = address % align;
    let offset = if remainder == 0 { 0 } else { align - remainder };

    (raw_vec, offset)
}
