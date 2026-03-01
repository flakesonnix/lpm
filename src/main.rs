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
mod executor;
mod aur;

use clap::{Parser, Subcommand, CommandFactory};
use clap_complete::generate;

#[derive(Parser)]
#[command(author, version, about = "LPM - LucyOS Package Manager", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    
    #[arg(short, long, global = true)]
    clear_cache: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize a new LPM project
    Init {
        #[arg(short, long)]
        directory: Option<String>,
    },
    
    /// Full build: download, generate, compile, and create stage3 tarball
    Build {
        #[arg(short, long)]
        dir: Option<String>,
        #[arg(short, long)]
        jobs: Option<u32>,
        #[arg(short, long, default_value = "all")]
        stage: String,
        #[arg(long)]
        skip_download: bool,
        #[arg(long)]
        no_stage3: bool,
    },
    
    /// Resolve BLFS dependencies and optionally build them
    Resolve {
        #[arg(short, long)]
        url: String,
        #[arg(short, long)]
        dir: Option<String>,
        #[arg(short, long, default_value = "4")]
        jobs: u32,
        #[arg(long)]
        include_optional: bool,
        #[arg(long)]
        build: bool,
        #[arg(long)]
        stage3: bool,
    },
    
    /// Generate package build scripts from templates
    Generate,
    
    /// Interactive TUI for all operations
    Tui,
    
    /// Manage configuration and USE flags
    Config {
        #[arg(long)]
        list: bool,
        #[arg(long)]
        enable: Option<String>,
        #[arg(long)]
        disable: Option<String>,
        #[arg(long)]
        package: Option<String>,
    },
    
    /// Manage cache (sources, builds, HTTP)
    Cache {
        #[arg(long)]
        stats: bool,
        #[arg(long)]
        clear: bool,
    },
    
    /// Convert AUR packages to LPM format
    Aur {
        #[arg(short, long)]
        package: Option<String>,
        #[arg(short, long)]
        file: Option<String>,
        #[arg(short, long)]
        output: Option<String>,
    },
    
    /// Generate shell completion scripts
    Completion {
        #[arg(short, long, default_value = "bash")]
        shell: String,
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
        Commands::Build { dir, jobs, stage, skip_download, no_stage3 } => {
            commands::full_build(dir, jobs, stage, skip_download, !no_stage3).await;
        }
        Commands::Resolve { url, dir, jobs, include_optional, build, stage3 } => {
            commands::resolve(url.clone(), dir.clone(), jobs, include_optional, None, None).await;
            if build || stage3 {
                let file = std::env::var("HOME")
                    .map(|h| format!("{}/LPM/build/dependencies.txt", h))
                    .ok();
                commands::build_deps(file, dir, jobs, None, None, stage3, false).await;
            }
        }
        Commands::Generate => {
            commands::generate().await;
        }
        Commands::Tui => {
            if let Err(e) = commands::tui() {
                eprintln!("TUI error: {}", e);
            }
        }
        Commands::Config { list, enable, disable, package } => {
            commands::config(list, enable, disable, package);
        }
        Commands::Cache { stats, clear } => {
            commands::cache(stats, clear, clear, clear, clear);
        }
        Commands::Aur { package, file, output } => {
            let output_dir = std::path::PathBuf::from(output.unwrap_or_else(|| "output".to_string()));
            
            if let Some(pkg) = package {
                if let Err(e) = crate::aur::AurConverter::convert_package(&pkg, &output_dir).await {
                    eprintln!("Error: {}", e);
                }
            } else if let Some(f) = file {
                let path = std::path::PathBuf::from(&f);
                if let Err(e) = crate::aur::AurConverter::convert_local(&path, &output_dir) {
                    eprintln!("Error: {}", e);
                }
            } else {
                eprintln!("Error: Specify --package <name> or --file <path>");
            }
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
                    std::process::exit(1);
                }
            };
            generate(shell_type, &mut cmd, "lpm", &mut std::io::stdout());
        }
    }
}
