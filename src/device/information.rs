use std::{
    fs::{canonicalize, read_to_string},
    path::PathBuf,
    process::Output,
};

use crate::{Result, error::Error, system::execute};

/// Represents a block device's key physical and logical attributes.
#[derive(Debug)]
pub struct Information {
    pub path: PathBuf,
    pub physical_block_size: u32,
    pub optimal_block_size: String,
    pub block_size: u64,
    pub optimal_scheme: String,
    pub optimal_filesystem: String,
}

/// Collects device metadata and derives optimal settings.
///
/// - Determines physical and logical block size.
/// - Chooses optimal partitioning scheme (MBR/GPT) and filesystem.
pub fn collect_information(device: &str) -> Result<Information> {
    let device_path: PathBuf =
        canonicalize(device).map_err(|_| Error::DeviceNotFound(device.to_string()))?;

    let device_name: String = device_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| Error::DeviceNotFound(device.to_string()))?
        .to_string();

    let device_physical_block_size: u32 = read_to_string(format!(
        "/sys/block/{}/queue/physical_block_size",
        device_name
    ))?
    .trim()
    .parse::<u32>()
    .map_err(|_| {
        Error::ParsePhysicalBlockSize(format!(
            "Failed to parse physical_block_size from {}",
            device_name
        ))
    })?;

    let device_optimal_block_size: String = format!(
        "{}M",
        ((device_physical_block_size as u64 * 8192).clamp(4 * 1024 * 1024, 64 * 1024 * 1024)
            / (1024 * 1024))
    );

    let blockdev_output: Output =
        execute("blockdev", &["--getsize64", &device_path.to_string_lossy()])?;
    let device_block_size: u64 = String::from_utf8_lossy(&blockdev_output.stdout)
        .trim()
        .parse::<u64>()
        .map_err(|_| Error::DeviceNotFound(device.to_string()))?;

    let size_gib: f64 = device_block_size as f64 / 1024f64 / 1024f64 / 1024f64;
    let (device_optimal_scheme, device_optimal_filesystem): (String, String) = if size_gib <= 32.0 {
        // Small to medium devices (≤32 GiB): prefer MBR + FAT32
        ("mbr".to_string(), "fat32".to_string())
    } else {
        // Larger devices (>32 GiB): prefer GPT + exFAT
        ("gpt".to_string(), "exfat".to_string())
    };

    Ok(Information {
        path: device_path,
        physical_block_size: device_physical_block_size,
        optimal_block_size: device_optimal_block_size,
        block_size: device_block_size,
        optimal_scheme: device_optimal_scheme,
        optimal_filesystem: device_optimal_filesystem,
    })
}

/// Parses size strings like "8M" or "512K" into bytes.
pub fn parse_size_to_bytes(s: &str) -> Result<usize> {
    let s = s.trim().to_lowercase();
    let (num_part, unit_part) = s
        .chars()
        .partition::<String, _>(|c| c.is_ascii_digit() || *c == '.');

    let value: f64 = num_part
        .parse()
        .map_err(|_| Error::InvalidInput(format!("Invalid numeric value in block size '{}'", s)))?;

    let bytes = match unit_part.trim() {
        "" => value,
        "k" | "kb" => value * 1024.0,
        "m" | "mb" => value * 1024.0 * 1024.0,
        "g" | "gb" => value * 1024.0 * 1024.0 * 1024.0,
        other => {
            return Err(Error::InvalidInput(format!(
                "Unknown size suffix '{}'. Expected '', K, M, or G.",
                other
            )));
        }
    };

    Ok(bytes as usize)
}
