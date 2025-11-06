use indicatif::ProgressBar;
use std::{
    borrow::Cow,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Output, id},
    thread::sleep,
    time::Duration,
};

use crate::{
    device::Information,
    error::{Error, Result},
    system::{execute, spawn_execute},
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

/// Fills the encrypted container with zeros using `dd`, tracking progress via `/proc/<pid>/io`.
pub fn fill_with_zero(ui: &Ui, encrypted_container: &Path, device: &Information) -> Result<()> {
    ui.info(&format!(
        "  $ dd if=/dev/zero of={} bs={} oflag=direct conv=fsync",
        encrypted_container.display(),
        device.optimal_block_size
    ));

    let mut child: Child = spawn_execute(
        "dd",
        &[
            "if=/dev/zero",
            &format!("of={}", encrypted_container.display()),
            &format!("bs={}", device.optimal_block_size),
            "oflag=direct",
            "conv=fsync",
        ],
    )?;

    track_progress(ui, &mut child, device)?;
    wait_dd_completion(child)?;
    Ok(())
}

/// Tracks `dd` progress by reading `/proc/<pid>/io` for written bytes.
fn track_progress(ui: &Ui, child: &mut Child, device: &Information) -> Result<()> {
    let pid: u32 = child.id();
    let proc_io_path: String = format!("/proc/{}/io", pid);
    let pb: ProgressBar = ui.progress_bar(device.block_size);
    let poll: Duration = Duration::from_millis(100);
    let mut last_written: u64 = 0u64;

    while child
        .try_wait()
        .map_err(|e| Error::ProgramExecution(format!("Check of 'dd' failed: {}", e)))?
        .is_none()
    {
        if let Ok(mut f) = File::open(&proc_io_path) {
            let mut contents = String::new();
            if f.read_to_string(&mut contents).is_ok()
                && let Some(line) = contents.lines().find(|l| l.starts_with("write_bytes:"))
                && let Some(bytes_str) = line.split_whitespace().nth(1)
                && let Ok(bytes_written) = bytes_str.parse::<u64>()
                && bytes_written > last_written
            {
                last_written = bytes_written;
                pb.set_position(bytes_written.min(device.block_size));
            }
        }
        sleep(poll);
    }

    pb.set_position(device.block_size);
    pb.finish_with_message("Done");

    Ok(())
}

/// Waits for the `dd` process to complete and handles common exit conditions.
pub fn wait_dd_completion(child: Child) -> Result<()> {
    let output: Output = child
        .wait_with_output()
        .map_err(|e| Error::ProgramExecution(format!("Failed to wait for 'dd': {}", e)))?;

    let stderr: String = String::from_utf8_lossy(&output.stderr).to_lowercase();
    let stdout: String = String::from_utf8_lossy(&output.stdout).to_lowercase();

    if !output.status.success() {
        if stderr.contains("no space left on device") || stdout.contains("no space left on device")
        {
            return Ok(());
        }
        return Err(Error::ProgramExecution(format!(
            "dd failed: {}",
            stderr.trim()
        )));
    }

    Ok(())
}
