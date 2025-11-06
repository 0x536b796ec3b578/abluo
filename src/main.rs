#![forbid(unsafe_code)]

mod cli;
mod device;
mod error;
mod system;
mod ui;

use crate::cli::Parameters;
use crate::device::{Information, collect_information, format, partition, secure_wipe};
use crate::error::Result;
use crate::system::{check_dependencies, check_root};
use crate::ui::Ui;

fn main() {
    // Initialize tracing before anything else
    // initialize_tracing();

    if let Err(e) = run() {
        eprintln!("> {}", e);
        std::process::exit(1);
    }
}

/// Runs the main program logic.
///
/// Returns a `Result` so we can propagate any recoverable error back to `main()`.
fn run() -> Result<()> {
    // Parse command-line arguments
    let parameters: Parameters = cli::parse();

    // Initialize UI with the correct number of steps
    let ui: Ui = Ui::new(parameters.verbose, if parameters.wipe_only { 3 } else { 5 });

    // Validate privileges and system dependencies
    check_root()?;
    check_dependencies()?;

    // Collect and display device information
    let device_information: Information = collect_information(&parameters.device)?;

    // Perform operations based on parameters
    if parameters.wipe_only {
        secure_wipe(&ui, &device_information)?
    } else {
        secure_wipe(&ui, &device_information)?;
        partition(&ui, &parameters, &device_information)?;
        format(&ui, &parameters, &device_information)?;
    }

    println!("> Done! Device is clean and ready for use.");
    Ok(())
}
