use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use std::sync::Arc;

/// Controls user interface output and progress display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verbosity {
    Quiet,
    Verbose,
}

/// Abluo user interface manager.
///
/// Provides progress bars and structured output depending on verbosity.
#[derive(Clone)]
pub struct Ui {
    verbosity: Verbosity,
    multi: Arc<MultiProgress>,
    total_steps: usize,
}

impl Ui {
    /// Creates a new `Ui` instance with the specified verbosity and total number of steps.
    pub fn new(verbose: bool, total_steps: usize) -> Self {
        Self {
            verbosity: if verbose {
                Verbosity::Verbose
            } else {
                Verbosity::Quiet
            },
            multi: Arc::new(MultiProgress::new()),
            total_steps,
        }
    }

    /// Displays a step spinner for a given operation.
    pub fn step(&self, step_num: usize, message: &str) -> ProgressBar {
        println!("[{}/{}] {}", step_num, self.total_steps, message);
        let pb: ProgressBar = self.multi.add(ProgressBar::new_spinner());
        pb.set_style(
            ProgressStyle::with_template("{spinner:.green} [{pos}/{len}] {msg}")
                .unwrap()
                .tick_chars("/|\\- "),
        );
        pb.set_length(self.total_steps as u64);
        pb.set_position(step_num as u64);
        pb.set_message(message.to_owned());
        pb
    }

    /// Creates a byte-level progress bar for data operations.
    pub fn progress_bar(&self, total_bytes: u64) -> ProgressBar {
        let pb: ProgressBar = self.multi.add(ProgressBar::new(total_bytes));
        pb.set_style(
            ProgressStyle::with_template(
                "{spinner:.green} [{elapsed_precise}] [{wide_bar:.cyan/blue}] \
                 {bytes}/{total_bytes} ({eta})",
            )
            .unwrap()
            .progress_chars("#>-"),
        );
        pb
    }

    /// Prints an informational message if verbosity is enabled.
    pub fn info(&self, message: &str) {
        if self.verbosity == Verbosity::Verbose {
            println!("{}", message);
        }
    }
}
