mod parser;
mod command_parser;
mod html;
mod scraper;
mod package_list;

use scraper::scrape_commands;
use parser::{Package, BuildStage};
use package_list::{get_package_list, PackageInfo};

async fn scrape_stage(url: &str) -> Vec<parser::ParsedCommand> {
    match scrape_commands(url, "pre.userinput").await {
        Ok(commands) => commands,
        Err(e) => {
            eprintln!("  Error: {}", e);
            Vec::new()
        }
    }
}

async fn process_package(pkg_info: &PackageInfo) -> Option<Package> {
    println!("Processing: {}", pkg_info.name);
    
    let mut prepare_host = Vec::new();
    let mut temp_tools = Vec::new();
    let mut package = Vec::new();
    
    if let Some(ref url) = pkg_info.prepare_host {
        println!("  - prepare_host: {}", url);
        prepare_host = scrape_stage(url).await;
    }
    
    if let Some(ref url) = pkg_info.temp_tools {
        println!("  - temp_tools: {}", url);
        temp_tools = scrape_stage(url).await;
    }
    
    if let Some(ref url) = pkg_info.package {
        println!("  - package: {}", url);
        package = scrape_stage(url).await;
    }
    
    if prepare_host.is_empty() && temp_tools.is_empty() && package.is_empty() {
        println!("  No commands found, skipping...");
        return None;
    }
    
    let mut pkg = Package::new(&pkg_info.name, "1.0.0");
    pkg.set_description(&format!("Package: {}", pkg_info.name));
    
    if !prepare_host.is_empty() {
        pkg.add_stage(BuildStage::PrepareHost, prepare_host);
    }
    if !temp_tools.is_empty() {
        pkg.add_stage(BuildStage::TempTools, temp_tools);
    }
    if !package.is_empty() {
        pkg.add_stage(BuildStage::Package, package);
    }
    
    Some(pkg)
}

use clap::{Parser, Subcommand};
use serde::{Serialize, Deserialize};
use std::path::Path;
use crossterm::{
    execute,
    event::{self, Event, KeyCode, KeyEventKind},
    terminal::{disable_raw_mode, enable_raw_mode, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
    style::{Color, Print, Stylize, ResetColor, SetForegroundColor},
};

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
    /// Generate all package scripts (default/legacy behavior)
    Generate,
    /// Create a stage3 tarball from generated packages
    Stage3,
    /// Interactive TUI setup
    Setup,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct LucyosConfig {
    pub output_dir: String,
    pub pkgbuild_template: String,
    pub lfs_index_url: String,
    pub arch: String,
    pub source_dir: Option<String>,
    pub log_dir: Option<String>,
    pub jobs: Option<u32>,
    pub parallel_build: Option<bool>,
}

impl Default for LucyosConfig {
    fn default() -> Self {
        Self {
            output_dir: "output".to_string(),
            pkgbuild_template: "default".to_string(),
            lfs_index_url: "https://linuxfromscratch.org/~thomas/multilib-m32/index.html".to_string(),
            arch: "x86_64".to_string(),
            source_dir: Some("sources".to_string()),
            log_dir: Some("logs".to_string()),
            jobs: Some(4),
            parallel_build: Some(true),
        }
    }
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init { directory } => {
            let dir = directory.unwrap_or_else(|| "lucyos_data".to_string());
            let config_path = format!("{}/lucyos.toml", dir);
            let output_dir = format!("{}/output", dir);

            println!("{}", format!("Initializing Lucyos environment in directory: {}", dir).bold());
            println!("");

            // Step 1: Try to create main directory
            if std::fs::create_dir_all(&dir).is_ok() {
                println!("  {} Directory: {}", Stylize::green("[OK]"), dir);
            } else {
                eprintln!("  {} Could not create/access: {}", Stylize::red("[FAIL]"), dir);
            }

            // Step 2: Create output directory
            if std::fs::create_dir_all(&output_dir).is_ok() {
                println!("  {} Output: {}", Stylize::green("[OK]"), output_dir);
            } else {
                eprintln!("  {} Could not create: {}", Stylize::red("[FAIL]"), output_dir);
            }

            // Step 3: Create lucyos.toml if not present
            let default_conf = LucyosConfig::default();
            if !Path::new(&config_path).exists() {
                let toml = toml::to_string_pretty(&default_conf).expect("to serialize default config");
                if std::fs::write(&config_path, toml).is_ok() {
                    println!("  {} Config: {}", Stylize::green("[OK]"), config_path);
                } else {
                    eprintln!("  {} Could not write: {}", Stylize::red("[FAIL]"), config_path);
                }
            } else {
                println!("  {} Config exists: {}", Stylize::yellow("[SKIP]"), config_path);
            }

            // Step 4: Check for required dependencies
            let dependencies = vec![
                ("curl", "Download utilities"),
                ("tar", "Archive extraction"),
                ("xz", "XZ compression"),
                ("gzip", "Gzip compression"),
                ("bzip2", "Bzip2 compression"),
                ("zstd", "Zstd compression"),
                ("unzip", "ZIP extraction"),
                ("patch", "Patch application"),
                ("make", "Build tool"),
                ("gcc", "C compiler"),
                ("coreutils", "Core utilities"),
            ];
            
            println!("\n{}", Stylize::bold("Dependency check:"));
            let mut missing_count = 0;
            for (tool, desc) in dependencies.iter() {
                match std::process::Command::new("which").arg(tool).output() {
                    Ok(output) if output.status.success() => {
                        println!("  {}  {:12} - {}", Stylize::green("[OK]"), tool, desc);
                    },
                    _ => {
                        println!("  {}  {:12} - {}", Stylize::red("[MISSING]"), tool, desc);
                        missing_count += 1;
                    }
                }
            }
            println!("");
            
            let status = if missing_count > 0 {
                Stylize::yellow(format!("[WARN] {} missing dependencies. Some features may not work.", missing_count)).to_string()
            } else {
                Stylize::green("[SUCCESS] All dependencies found!").to_string()
            };
            println!("{}", status);
            
            println!("\n{}", Stylize::bold("Config fields:"));
            println!("  output_dir:       {}", default_conf.output_dir);
            println!("  source_dir:       {:?}", default_conf.source_dir);
            println!("  log_dir:          {:?}", default_conf.log_dir);
            println!("  jobs:             {:?}", default_conf.jobs);
            println!("  parallel_build:   {:?}", default_conf.parallel_build);
            println!("\n{}", "Run 'lucyos generate' to create package scripts.".cyan());
        }
        Commands::Generate => {
            let index_url = "https://linuxfromscratch.org/~thomas/multilib-m32/index.html";
            println!("Fetching package list from: {}\n", index_url);
    
            match get_package_list(index_url).await {
                Ok(packages) => {
                    println!("Found {} packages\n", packages.len());
    
                    for pkg_info in &packages {
                        if let Some(pkg) = process_package(pkg_info).await {
                            let (init_script, pkgbuild) = pkg.generate_all();
                            let output_dir = format!("output/{}", pkg_info.name);
                            std::fs::create_dir_all(&output_dir).ok();
                            std::fs::write(format!("{}/PKGBUILD", output_dir), &pkgbuild).ok();
                            std::fs::write(format!("{}/init.sh", output_dir), &init_script).ok();
                            println!("  -> Written to {}/\n", output_dir);
                        }
                    }
                    println!("\nDone! All packages written to output/");
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                }
            }
        }
        Commands::Stage3 => {
            create_stage3().await;
        }
        Commands::Setup => {
            run_setup_tui().await;
        }
    }
}

async fn create_stage3() {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let build_dir = format!("{}/LucyOS/build", home);
    let stage3_dir = format!("{}/stage3", build_dir);
    
    // Find the project root (where output/ is)
    let project_root = std::env::current_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
        .to_string_lossy()
        .to_string();
    
    let output_dir = format!("{}/output", project_root);
    let stage3_tarball = format!("{}/lucyos-stage3.tar.xz", stage3_dir);
    
    println!("{}", format!("Creating stage3 tarball...").bold());
    println!("  Build directory: {}", build_dir);
    println!("  Source: {}", output_dir);
    println!("  Target: {}", stage3_tarball);
    println!("");
    
    // Check if output directory exists
    if !std::path::Path::new(&output_dir).exists() {
        eprintln!("  {} Output directory not found: {}", Stylize::red("[FAIL]"), output_dir);
        eprintln!("  {} Run 'lucyos generate' first to create packages.", "[INFO]".cyan());
        return;
    }
    
    // Create stage3 directory
    if let Err(e) = std::fs::create_dir_all(&stage3_dir) {
        eprintln!("  {} Failed to create directory: {}", Stylize::red("[FAIL]"), e);
        return;
    }
    println!("  {} Created directory: {}", Stylize::green("[OK]"), stage3_dir);
    
    // Package the output into a stage3 tarball
    if package_stage3(&output_dir, &stage3_tarball).await {
        println!("");
        println!("  {} Stage3 tarball created: {}", Stylize::green("[OK]"), stage3_tarball);
        println!("\n{}", "Stage3 ready at:".bold());
        println!("  {}", stage3_tarball);
        println!("\n{}", "To extract:".cyan());
        println!("  tar -xJf {}", stage3_tarball);
    } else {
        eprintln!("  {} Failed to create stage3 tarball", Stylize::red("[FAIL]"));
    }
}

async fn package_stage3(source_dir: &str, tarball_path: &str) -> bool {
    println!("  {} Packaging {} into stage3...", "[INFO]".cyan(), source_dir);
    
    // Count packages
    let packages: Vec<_> = std::fs::read_dir(source_dir)
        .map(|entries| {
            entries.filter_map(|e| e.ok())
                .filter(|e| e.path().is_dir())
                .collect()
        })
        .unwrap_or_default();
    
    println!("  {} Found {} packages", "[INFO]".cyan(), packages.len());
    
    // Create tarball
    let output = std::process::Command::new("tar")
        .args([
            "-C", source_dir,
            "-cJf", tarball_path,
            "."
        ])
        .output();
    
    match output {
        Ok(o) if o.status.success() => {
            // Get file size
            if let Ok(meta) = std::fs::metadata(tarball_path) {
                let size_mb = meta.len() as f64 / 1_048_576.0;
                println!("  {} Tarball size: {:.2} MB", "[INFO]".cyan(), size_mb);
            }
            true
        }
        Ok(o) => {
            eprintln!("  {} tar failed: {}", Stylize::red("[FAIL]"), 
                String::from_utf8_lossy(&o.stderr));
            false
        }
        Err(e) => {
            eprintln!("  {} tar error: {}", Stylize::red("[FAIL]"), e);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_default() {
        let config = LucyosConfig::default();
        assert_eq!(config.output_dir, "output");
        assert_eq!(config.arch, "x86_64");
        assert_eq!(config.jobs, Some(4));
        assert_eq!(config.parallel_build, Some(true));
    }

    #[test]
    fn test_config_serialization() {
        let config = LucyosConfig::default();
        let toml_str = toml::to_string_pretty(&config).unwrap();
        assert!(toml_str.contains("output_dir"));
        assert!(toml_str.contains("output"));
    }

    #[test]
    fn test_config_deserialization() {
        let toml_str = r#"
output_dir = "custom_output"
pkgbuild_template = "custom"
lfs_index_url = "https://example.com"
arch = "i686"
source_dir = "my_sources"
log_dir = "my_logs"
jobs = 8
parallel_build = false
"#;
        let config: LucyosConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(config.output_dir, "custom_output");
        assert_eq!(config.arch, "i686");
        assert_eq!(config.jobs, Some(8));
        assert_eq!(config.parallel_build, Some(false));
    }

    #[test]
    fn test_config_optional_fields() {
        let toml_str = r#"
output_dir = "output"
pkgbuild_template = "default"
lfs_index_url = "https://linuxfromscratch.org"
arch = "x86_64"
"#;
        let config: LucyosConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(config.source_dir, None);
        assert_eq!(config.log_dir, None);
    }
}

async fn run_setup_tui() {
    let options = vec![
        "Initialize Project",
        "Generate Packages", 
        "Create Stage3",
        "Check Dependencies",
        "View Config",
        "Exit",
    ];
    
    let stdout = std::io::stdout();
    let mut stdout = stdout;
    
    if enable_raw_mode().is_err() {
        println!("\n{} Setup Wizard", Stylize::cyan("LucyOS").bold());
        println!("=====================\n");
        println!("Running in non-interactive mode...\n");
        
        for (i, option) in options.iter().enumerate() {
            println!("  {}) {}", i + 1, option);
        }
        println!("\n  Use 'lucyos init', 'lucyos generate', or 'lucyos stage3' commands directly.");
        return;
    }
    
    let mut selected = 0;
    
    if let Err(e) = execute!(stdout, EnterAlternateScreen, Clear(ClearType::All)) {
        disable_raw_mode().ok();
        eprintln!("Failed to setup terminal: {}", e);
        return;
    }
    
    loop {
        let _ = execute!(stdout, Clear(ClearType::All));
        
        let _ = execute!(
            stdout,
            SetForegroundColor(Color::Cyan),
            Print("╔════════════════════════════════════════╗\n"),
            Print("║         LucyOS Setup Wizard           ║\n"),
            Print("╚════════════════════════════════════════╝\n"),
            ResetColor,
            Print("\n"),
        );
        
        for (i, option) in options.iter().enumerate() {
            if i == selected {
                let _ = execute!(
                    stdout,
                    SetForegroundColor(Color::Green),
                    Print(format!("  > {}\n", option)),
                    ResetColor
                );
            } else {
                let _ = execute!(
                    stdout,
                    SetForegroundColor(Color::White),
                    Print(format!("    {}\n", option)),
                    ResetColor
                );
            }
        }
        
        let _ = execute!(
            stdout,
            Print("\n"),
            SetForegroundColor(Color::DarkGrey),
            Print("Use arrow keys to navigate, Enter to select, Esc to exit\n"),
            ResetColor
        );
        
        if let Event::Key(key) = event::read().unwrap() {
            if key.kind == KeyEventKind::Press {
                match key.code {
                    KeyCode::Up => {
                        if selected > 0 {
                            selected -= 1;
                        }
                    }
                    KeyCode::Down => {
                        if selected < options.len() - 1 {
                            selected += 1;
                        }
                    }
                    KeyCode::Enter => {
                        let _ = execute!(stdout, LeaveAlternateScreen);
                        disable_raw_mode().unwrap();
                        
                        match selected {
                            0 => {
                                println!("\n{}", Stylize::cyan("Running initialization...").bold());
                                println!("  {} Use 'lucyos init' to initialize", Stylize::yellow("[INFO]"));
                            }
                            1 => {
                                println!("\n{}", Stylize::cyan("Generating packages...").bold());
                                println!("  {} Use 'lucyos generate' to generate packages", Stylize::yellow("[INFO]"));
                            }
                            2 => {
                                println!("\n{}", Stylize::cyan("Creating stage3...").bold());
                                println!("  {} Use 'lucyos stage3' to create stage3 tarball", Stylize::yellow("[INFO]"));
                            }
                            3 => {
                                println!("\n{}", Stylize::cyan("Checking dependencies...").bold());
                                check_dependencies_tui();
                            }
                            4 => {
                                println!("\n{}", Stylize::cyan("Current config:").bold());
                                let config = LucyosConfig::default();
                                println!("  output_dir:     {}", config.output_dir);
                                println!("  source_dir:     {:?}", config.source_dir);
                                println!("  log_dir:        {:?}", config.log_dir);
                                println!("  jobs:           {:?}", config.jobs);
                                println!("  parallel_build: {:?}", config.parallel_build);
                            }
                            5 => {
                                println!("\n{}", Stylize::green("Goodbye!").bold());
                            }
                            _ => {}
                        }
                        
                        if selected != 5 {
                            println!("\n  Press Enter to continue...");
                            let _ = event::read();
                        }
                        break;
                    }
                    KeyCode::Esc => {
                        let _ = execute!(stdout, LeaveAlternateScreen);
                        disable_raw_mode().unwrap();
                        return;
                    }
                    _ => {}
                }
            }
        }
    }
    
    let _ = execute!(stdout, LeaveAlternateScreen);
    disable_raw_mode().unwrap();
}

fn check_dependencies_tui() {
    let dependencies = vec![
        ("curl", "Download utilities"),
        ("tar", "Archive extraction"),
        ("xz", "XZ compression"),
        ("gzip", "Gzip compression"),
        ("bzip2", "Bzip2 compression"),
        ("zstd", "Zstd compression"),
        ("unzip", "ZIP extraction"),
        ("patch", "Patch application"),
        ("make", "Build tool"),
        ("gcc", "C compiler"),
    ];
    
    println!("\n{}", Stylize::bold("Dependency check:"));
    
    for (tool, desc) in dependencies.iter() {
        let found = std::process::Command::new("which")
            .arg(tool)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        
        if found {
            println!("  {} {:12} - {}", Stylize::green("[OK]"), tool, desc);
        } else {
            println!("  {} {:12} - {}", Stylize::red("[MISSING]"), tool, desc);
        }
    }
}
