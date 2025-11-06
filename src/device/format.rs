use std::path::Path;

use crate::{
    cli::Parameters,
    device::Information,
    error::{Error, Result},
    system::execute,
    ui::Ui,
};

/// Creates a filesystem on the first partition of the provided device.
///
/// # Behavior
/// - If `--auto` is passed, the optimal filesystem is chosen based on device size.
/// - Otherwise, the format specified via `--format` is used.
/// - Supports FAT32 and exFAT only.
pub fn format(ui: &Ui, parameters: &Parameters, device: &Information) -> Result<()> {
    // Select filesystem type and corresponding mkfs command.
    let (fs_type, mkfs) = select_filesystem(parameters, device)?;

    // Typically, the partition is at `<device>1`
    let partition_path = format!("{}1", device.path.to_string_lossy());
    if !Path::new(&partition_path).exists() {
        return Err(Error::DeviceNotFound(partition_path));
    }

    // Build mkfs arguments dynamically.
    let mut args = Vec::new();
    if fs_type.eq_ignore_ascii_case("fat32") {
        args.extend(["-F", "32"]);
    }
    args.push(&partition_path);

    // User feedback and tracing
    ui.step(5, &format!("Creating filesystem '{}'...", fs_type));
    ui.info(&format!("  $ {} {}", mkfs, args.join(" ")));

    // Execute mkfs
    execute(mkfs, &args)?;

    Ok(())
}

/// Determines which filesystem tool to use based on parameters and device info.
fn select_filesystem(
    parameters: &Parameters,
    device: &Information,
) -> Result<(&'static str, &'static str)> {
    if parameters.auto {
        match device.optimal_filesystem.as_str() {
            "fat32" => Ok(("fat32", "mkfs.fat")),
            "exfat" => Ok(("exfat", "mkfs.exfat")),
            other => Err(Error::InvalidInput(format!(
                "Automatic selection returned unsupported filesystem '{}'",
                other
            ))),
        }
    } else {
        match parameters.format.as_deref() {
            Some("fat32") => Ok(("fat32", "mkfs.fat")),
            Some("exfat") => Ok(("exfat", "mkfs.exfat")),
            Some(other) => Err(Error::InvalidInput(format!(
                "Unsupported filesystem format '{}'. Choose 'fat32' or 'exfat'.",
                other
            ))),
            None => Err(Error::InvalidInput(
                "No filesystem format provided. Use '--format fat32|exfat' or '--auto'."
                    .to_string(),
            )),
        }
    }
}
