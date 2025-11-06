use clap::{ArgGroup, Parser, command};

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
#[command(
    group(
        ArgGroup::new("mode")
            .args(&["wipe_only", "auto", "format"])
            .required(true)
            .multiple(false)
    )
)]
pub struct Parameters {
    /// Select the device to wipe
    pub device: String,

    /// Identifies the optimal partition scheme and file system format based on the device
    #[arg(long)]
    pub auto: bool,

    /// Specify the desired formatting type (fat32/exfat)
    #[arg(short = 'f', long)]
    pub format: Option<String>,

    /// Wipe the device only (does not create a partition and format the disk)
    #[arg(long)]
    pub wipe_only: bool,

    /// Verbose mode (-v)
    #[clap(short, long)]
    pub verbose: bool,
}

pub fn parse() -> Parameters {
    Parameters::parse()
}
