mod commands;
mod config;
mod parser;
mod command_parser;
mod html;
mod scraper;
mod package_list;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize the lucyos project
    Init {
        /// Optional directory to create/init
        #[arg(short, long)]
        directory: Option<String>,
    },
    /// Generate all package scripts
    Generate,
    /// Create a stage3 tarball from generated packages
    Stage3,
    /// Interactive ncurses setup
    Setup,
    /// Build a Gentoo-style stage3 from LFS packages
    Build {
        /// Build directory (default: $HOME/LucyOS/build)
        #[arg(short, long)]
        dir: Option<String>,
        /// Number of parallel jobs
        #[arg(short, long, default_value = "4")]
        jobs: u32,
        /// Build stage (cross, temp, chroot, final, all)
        #[arg(short, long, default_value = "all")]
        stage: String,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init { directory } => {
            commands::init(directory);
        }
        Commands::Generate => {
            commands::generate().await;
        }
        Commands::Stage3 => {
            commands::stage3();
        }
        Commands::Setup => {
            commands::setup();
        }
        Commands::Build { dir, jobs, stage } => {
            commands::build(dir, jobs, stage).await;
        }
    }
}
