use crate::{
    cli::Parameters,
    device::Information,
    error::{Error, Result},
    system::execute,
    ui::Ui,
};

/// Creates a new partition table and a single primary partition on the device.
///
/// # Behavior
/// - Automatically determines the scheme and filesystem when `--auto` is used.
/// - Otherwise, follows explicit user parameters.
pub fn partition(ui: &Ui, parameters: &Parameters, device: &Information) -> Result<()> {
    let (scheme, fs_type): (String, String) = fetch_scheme_and_fstype(parameters, device)?;

    ui.step(4, &format!("Creating '{}' partition table...", scheme));
    create_partition(ui, device, &scheme, &fs_type)?;

    Ok(())
}

/// Determines the partitioning scheme (MBR or GPT) and filesystem type.
///
/// # Example
/// - For `--auto` on small devices → MBR/FAT32
/// - For large devices → GPT/ExFAT
pub fn fetch_scheme_and_fstype(
    parameters: &Parameters,
    device: &Information,
) -> Result<(String, String)> {
    if parameters.auto {
        return Ok((
            device.optimal_scheme.to_owned(),
            device.optimal_filesystem.to_owned(),
        ));
    }

    match parameters.format.as_deref() {
        Some("fat32") => Ok(("mbr".to_string(), "fat32".to_string())),
        Some("exfat") => Ok(("gpt".to_string(), "exfat".to_string())),
        Some(other) => Err(Error::InvalidInput(format!(
            "Unsupported filesystem format '{}'. Choose 'fat32' or 'exfat'.",
            other
        ))),
        None => Err(Error::InvalidInput(
            "No filesystem format provided. Use '--format fat32|exfat' or '--auto'.".to_string(),
        )),
    }
}

/// Creates the partition label and one full-size partition using `parted`.
fn create_partition(ui: &Ui, device: &Information, scheme: &str, fs_type: &str) -> Result<()> {
    let label: &str = match scheme {
        "gpt" => "gpt",
        "mbr" => "msdos",
        _ => {
            return Err(Error::InvalidInput(format!("Unknown scheme: {}", scheme)));
        }
    };

    let device_path = device.path.to_string_lossy();
    ui.info(&format!("  $ parted -s {} mklabel {}", &device_path, label));
    execute("parted", &["-s", &device_path, "mklabel", label])?;

    // Build mkpart command
    let mut mkpart_args = vec!["-s", &device_path, "mkpart", "primary"];
    if fs_type.eq_ignore_ascii_case("fat32") {
        mkpart_args.push("fat32");
    }
    mkpart_args.push("1MiB");
    mkpart_args.push("100%");

    ui.info(&format!(
        "  $ parted {}",
        mkpart_args
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
            .join(" ")
    ));
    execute("parted", &mkpart_args)?;

    Ok(())
}
