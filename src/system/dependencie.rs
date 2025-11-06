use std::process::{Child, Command, Output, Stdio};

use crate::error::{Error, Result};

/// Checks that all required system utilities are available in PATH.
///
/// Required tools:
/// - `cryptsetup`: for encryption and secure wiping
/// - `blockdev`: to query device size and info
/// - `parted`: to manage partition tables
/// - `mkfs.vfat` / `mkfs.fat`: to format FAT32
/// - `mkfs.exfat`: to format exFAT
pub fn check_dependencies() -> Result<()> {
    let programs: [&'static str; 5] = [
        "cryptsetup",
        "blockdev",
        "parted",
        "mkfs.vfat",
        "mkfs.exfat",
    ];

    for &program in &programs {
        if !program_available(program) {
            return Err(Error::MissingDependency(program.to_string()));
        }
    }

    Ok(())
}

/// Checks whether a program is available by running `program --version`.
fn program_available(program: &str) -> bool {
    if Command::new(program).arg("--version").output().is_ok() {
        return true;
    }

    // Fallback for mkfs.vfat -> mkfs.fat on some systems
    if program == "mkfs.vfat" {
        return Command::new("mkfs.fat").arg("--version").output().is_ok();
    }

    false
}

/// Executes a command and returns its `Output`.
///
/// Errors if the command fails or exits non-zero.
pub fn execute(program: &str, args: &[&str]) -> Result<Output> {
    let output: Output = Command::new(program).args(args).output().map_err(|e| {
        Error::ProgramExecution(format!("Failed to start program '{}': {}", program, e))
    })?;

    if !output.status.success() {
        return Err(Error::ProgramExecution(format!(
            "Command '{}' failed: {}",
            program,
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }

    Ok(output)
}

/// Spawns a long-running process (e.g. `dd`) and returns the handle.
pub fn spawn_execute(program: &str, args: &[&str]) -> Result<Child> {
    let child: Child = Command::new(program)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            Error::ProgramExecution(format!("Failed to start program '{}': {}", program, e))
        })?;

    Ok(child)
}
