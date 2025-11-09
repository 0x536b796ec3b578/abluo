use std::{
    borrow::Cow,
    cmp::min,
    fs::OpenOptions,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, id},
    thread::sleep,
    time::Duration,
};

use crate::{
    device::{Information, parse_size_to_bytes},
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

/// Fills the encrypted container with zeros.
pub fn fill_with_zero(ui: &Ui, encrypted_container: &Path, device: &Information) -> Result<()> {
    ui.info(&format!(
        " $ dd if=/dev/zero of={} bs={} oflag=direct conv=fsync",
        encrypted_container.display(),
        device.optimal_block_size
    ));

    let mut file = OpenOptions::new().write(true).open(encrypted_container)?;
    let block_bytes = parse_size_to_bytes(&device.optimal_block_size)?;
    let buffer = vec![0u8; block_bytes];
    let pb = ui.progress_bar(device.block_size);

    let mut written = 0u64;
    while written < device.block_size {
        let to_write = min(
            device.physical_block_size as u64,
            device.block_size - written,
        ) as usize;
        file.write_all(&buffer[..to_write])?;
        written += to_write as u64;
        pb.set_position(written);
    }

    file.sync_all()?;
    pb.finish_with_message("Done");

    Ok(())
}
