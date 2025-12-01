use std::{
    fs::{File, canonicalize, read_to_string},
    io::{Seek, SeekFrom},
    path::PathBuf,
};

use crate::{Result, error::Error};

/// Represents a block device's key physical and logical attributes.
#[derive(Debug)]
pub struct Information {
    pub path: PathBuf,
    pub physical_block_size: u32,
    pub optimal_block_size: usize,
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

    // 1. Get Physical Block Size
    let device_physical_block_size: u32 =
        read_sysfs_u32(&device_name, "physical_block_size").unwrap_or(512); // Fallback to 512 if missing

    // 2. Determine Optimal Block Size (Buffer Size)
    // First, try to read what the kernel/device recommends
    let sys_optimal_io_size: u32 = read_sysfs_u32(&device_name, "optimal_io_size").unwrap_or(0);

    let optimal_size: usize = if sys_optimal_io_size > 0 {
        sys_optimal_io_size as usize
    } else {
        // Fallback: (Physical * 8192), clamped between 4MB and 64MB
        ((device_physical_block_size as u64 * 8192).clamp(4 * 1024 * 1024, 64 * 1024 * 1024))
            as usize
    };

    // 3. Get Device Capacity (using Seek, as you implemented)
    let mut file = File::open(&device_path).map_err(Error::Io)?;
    let device_block_size = file.seek(SeekFrom::End(0)).map_err(Error::Io)?;

    // 4. Determine Scheme & Filesystem
    let size_gib: f64 = device_block_size as f64 / 1024.0_f64.powi(3);
    let (device_optimal_scheme, device_optimal_filesystem): (String, String) = if size_gib <= 32.0 {
        ("mbr".to_string(), "fat32".to_string())
    } else {
        ("gpt".to_string(), "exfat".to_string())
    };

    Ok(Information {
        path: device_path,
        physical_block_size: device_physical_block_size,
        optimal_block_size: optimal_size,
        block_size: device_block_size,
        optimal_scheme: device_optimal_scheme,
        optimal_filesystem: device_optimal_filesystem,
    })
}

/// Helper to read integers from /sys/block/...
fn read_sysfs_u32(device_name: &str, property: &str) -> Option<u32> {
    read_to_string(format!("/sys/block/{}/queue/{}", device_name, property))
        .ok()
        .and_then(|content| content.trim().parse::<u32>().ok())
}
