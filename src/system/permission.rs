use users::get_current_uid;

use crate::error::{Error, Result};

/// Ensures the program runs as root on a supported OS.
///
/// - On Linux: checks UID == 0
/// - On others: returns `UnsupportedOS`
pub fn check_root() -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        if get_current_uid() != 0 {
            return Err(Error::NonRootUser());
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        return Err(Error::UnsupportedOS());
    }

    Ok(())
}
