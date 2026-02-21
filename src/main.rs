mod commands;
mod config;
mod parser;
mod command_parser;
mod html;
mod scraper;
mod package_list;
mod cache;
mod dependency_resolver;
mod useflags;
mod privilege;

use clap::{Parser, Subcommand, CommandFactory};
use clap_complete::generate;

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    
    /// Clear the HTTP cache before running
    #[arg(short, long, global = true)]
    clear_cache: bool,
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
        /// Create stage3 tarball after build completes
        #[arg(long)]
        stage3: bool,
    },
    /// Generate shell completion scripts
    Completion {
        /// Shell type (bash, zsh, fish, elvish, powershell)
        #[arg(short, long, default_value = "bash")]
        shell: String,
    },
    /// Resolve dependencies and build packages from BLFS
    Resolve {
        /// BLFS package URL (e.g., xsoft/firefox.html)
        #[arg(short, long)]
        url: String,
        /// Build directory (default: $HOME/LucyOS/build)
        #[arg(short, long)]
        dir: Option<String>,
        /// Number of parallel jobs
        #[arg(short, long, default_value = "4")]
        jobs: u32,
        /// Include optional dependencies
        #[arg(long)]
        include_optional: bool,
        /// Use flags configuration file
        #[arg(long)]
        use_config: Option<String>,
        /// Build profile to use
        #[arg(long)]
        profile: Option<String>,
    },
    /// Manage USE flags
    UseFlags {
        /// List all USE flags
        #[arg(long)]
        list: bool,
        /// Enable a USE flag
        #[arg(long)]
        enable: Option<String>,
        /// Disable a USE flag
        #[arg(long)]
        disable: Option<String>,
        /// Set package-specific flags (format: package:flag1,flag2,-flag3)
        #[arg(long)]
        package: Option<String>,
        /// Use flags configuration file
        #[arg(long)]
        config: Option<String>,
    },
    /// Build packages from dependency list
    BuildDeps {
        /// Dependency list file (default: $HOME/LucyOS/build/dependencies.txt)
        #[arg(short, long)]
        file: Option<String>,
        /// Build directory (default: $HOME/LucyOS/build)
        #[arg(short, long)]
        dir: Option<String>,
        /// Number of parallel jobs
        #[arg(short, long, default_value = "4")]
        jobs: u32,
        /// Continue from specific package
        #[arg(long)]
        from: Option<String>,
        /// Stop after this package
        #[arg(long)]
        to: Option<String>,
        /// Create stage3 tarball after build
        #[arg(long)]
        stage3: bool,
        /// Dry run (show what would be built)
        #[arg(long)]
        dry_run: bool,
    },
    /// Launch interactive TUI
    Tui,
    /// Download MLFS source packages
    Download {
        /// Build directory (default: $HOME/LucyOS/build)
        #[arg(short, long)]
        dir: Option<String>,
    },
    /// Full build: download sources, generate scripts, and build stage3
    FullBuild {
        /// Build directory (default: $HOME/LucyOS/build)
        #[arg(short, long)]
        dir: Option<String>,
        /// Number of parallel jobs
        #[arg(short, long, default_value = "4")]
        jobs: u32,
        /// Build stage (cross, temp, chroot, final, all)
        #[arg(short, long, default_value = "all")]
        stage: String,
        /// Skip download if sources exist
        #[arg(long)]
        skip_download: bool,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    if cli.clear_cache {
        match html::clear_cache() {
            Ok(_) => eprintln!("Cache cleared"),
            Err(e) => eprintln!("Failed to clear cache: {}", e),
        }
    }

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
        Commands::Build { dir, jobs, stage, stage3 } => {
            commands::build(dir, jobs, stage, stage3).await;
        }
        Commands::Completion { shell } => {
            let mut cmd = Cli::command();
            let shell_type = match shell.as_str() {
                "bash" => clap_complete::Shell::Bash,
                "zsh" => clap_complete::Shell::Zsh,
                "fish" => clap_complete::Shell::Fish,
                "elvish" => clap_complete::Shell::Elvish,
                "powershell" => clap_complete::Shell::PowerShell,
                _ => {
                    eprintln!("Unsupported shell: {}", shell);
                    eprintln!("Supported shells: bash, zsh, fish, elvish, powershell");
                    std::process::exit(1);
                }
            };
            generate(shell_type, &mut cmd, "lucyos", &mut std::io::stdout());
        }
        Commands::Resolve { url, dir, jobs, include_optional, use_config, profile } => {
            commands::resolve(url, dir, jobs, include_optional, use_config, profile).await;
        }
        Commands::UseFlags { list, enable, disable, package, config } => {
            commands::useflags(list, enable, disable, package, config);
        }
        Commands::BuildDeps { file, dir, jobs, from, to, stage3, dry_run } => {
            commands::build_deps(file, dir, jobs, from, to, stage3, dry_run).await;
        }
        Commands::Tui => {
            if let Err(e) = commands::tui() {
                eprintln!("TUI error: {}", e);
            }
        }
        Commands::Download { dir } => {
            commands::download(dir).await;
        }
        Commands::FullBuild { dir, jobs, stage, skip_download } => {
            commands::full_build(dir, jobs, stage, skip_download).await;
        }
    }
}
