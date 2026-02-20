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
use colored::Colorize;
use serde::{Serialize, Deserialize};
use std::path::Path;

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
                println!("  {} Directory: {}", "[OK]".green(), dir);
            } else {
                eprintln!("  {} Could not create/access: {}", "[FAIL]".red(), dir);
            }

            // Step 2: Create output directory
            if std::fs::create_dir_all(&output_dir).is_ok() {
                println!("  {} Output: {}", "[OK]".green(), output_dir);
            } else {
                eprintln!("  {} Could not create: {}", "[FAIL]".red(), output_dir);
            }

            // Step 3: Create lucyos.toml if not present
            let default_conf = LucyosConfig::default();
            if !Path::new(&config_path).exists() {
                let toml = toml::to_string_pretty(&default_conf).expect("to serialize default config");
                if std::fs::write(&config_path, toml).is_ok() {
                    println!("  {} Config: {}", "[OK]".green(), config_path);
                } else {
                    eprintln!("  {} Could not write: {}", "[FAIL]".red(), config_path);
                }
            } else {
                println!("  {} Config exists: {}", "[SKIP]".yellow(), config_path);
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
            
            println!("\n{}", "Dependency check:".bold().underline());
            let mut missing_count = 0;
            for (tool, desc) in dependencies.iter() {
                match std::process::Command::new("which").arg(tool).output() {
                    Ok(output) if output.status.success() => {
                        println!("  {}  {:12} - {}", "[OK]".green(), tool, desc);
                    },
                    _ => {
                        println!("  {}  {:12} - {}", "[MISSING]".red(), tool, desc);
                        missing_count += 1;
                    }
                }
            }
            println!("");
            
            let status = if missing_count > 0 {
                format!("[WARN] {} missing dependencies. Some features may not work.", missing_count).yellow().to_string()
            } else {
                "[SUCCESS] All dependencies found!".green().to_string()
            };
            println!("{}", status);
            
            println!("\n{}", "Config fields:".bold().underline());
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
