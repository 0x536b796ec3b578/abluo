use crate::error::{Error, Result};

/// Ensures the program runs as root on a supported OS.
///
/// - On Linux: checks UID == 0
/// - On others: returns `UnsupportedOS`
pub fn check_root() -> Result<()> {
    #[cfg(unix)]
    {
        use nix::unistd::Uid;
        if !Uid::effective().is_root() {
            return Err(Error::NonRootUser());
        }
    }

    #[cfg(not(unix))]
    {
        return Err(Error::UnsupportedOS());
    }

    Ok(())
}
