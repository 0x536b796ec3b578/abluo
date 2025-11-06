use derive_more::From;
use regex::Regex;
use std::fmt;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, From)]
pub enum Error {
    DeviceNotFound(String),
    MissingDependency(String),
    ProgramExecution(String),
    ParsePhysicalBlockSize(String),
    InvalidInput(String),
    NonRootUser(),
    #[cfg(not(target_os = "linux"))]
    UnsupportedOS(),

    // -- Externals
    #[from]
    Io(std::io::Error),
}

impl Error {
    pub fn custom_msg(&self) -> String {
        match self {
            Error::ProgramExecution(msg) => {
                if msg.contains("Cannot use device") {
                    let regex: Regex = Regex::new(r"(/dev/\S+)").unwrap();
                    let device = regex
                        .captures(msg)
                        .and_then(|caps| caps.get(1))
                        .map(|m| m.as_str())
                        .unwrap_or("/dev/unknown");
                    format!(
                        "Cannot use device '{}' which is in use (already mapped or mounted).",
                        device
                    )
                } else {
                    msg.clone()
                }
            }
            Error::DeviceNotFound(msg) => format!("Device not found: '{}'", msg),
            Error::MissingDependency(msg) => format!("Missing dependency: '{}'", msg),
            Error::ParsePhysicalBlockSize(msg) => {
                format!("Failed to parse physical block size: '{}'", msg)
            }
            Error::InvalidInput(msg) => format!("Invalid input: '{}'", msg),
            Error::Io(err) => format!("IO error: {}", err),
            Error::NonRootUser() => {
                "This operation requires root privileges. Please re-run Abluo as root or with sudo."
                    .to_string()
            }
            #[cfg(not(target_os = "linux"))]
            Error::UnsupportedOS() =>
                "Unsupported operating system. Abluo currently supports Linux-based systems with standard utilities."
                    .to_string()
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = self.custom_msg();
        if msg.is_empty() {
            write!(f, "An error occurred")
        } else {
            write!(f, "{}", msg)
        }
    }
}
