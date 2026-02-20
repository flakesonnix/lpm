mod parser;
mod command_parser;
mod html;
mod scraper;
mod package_list;

use scraper::scrape_commands;
use command_parser::CommandParser;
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

#[derive(Serialize, Deserialize, Debug)]
pub struct LucyosConfig {
    pub output_dir: String,
    pub pkgbuild_template: String,
    pub lfs_index_url: String,
    pub arch: String,
}

impl Default for LucyosConfig {
    fn default() -> Self {
        Self {
            output_dir: "output".to_string(),
            pkgbuild_template: "default".to_string(),
            lfs_index_url: "https://linuxfromscratch.org/~thomas/multilib-m32/index.html".to_string(),
            arch: "x86_64".to_string(),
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

            let mut any_fail = false;
            println!("Initializing Lucyos environment in directory: {dir}\n");

            // Step 1: Try to create main directory
            if std::fs::create_dir_all(&dir).is_ok() {
                println!("[OK] Directory exists: {dir}");
            } else {
                eprintln!("[FAIL] Could not create or access directory: {dir}");
                any_fail = true;
            }

            // Step 2: Create output directory
            if std::fs::create_dir_all(&output_dir).is_ok() {
                println!("[OK] Output directory: {output_dir}");
            } else {
                eprintln!("[FAIL] Could not create output directory: {output_dir}");
                any_fail = true;
            }

            // Step 3: Create lucyos.toml if not present
            if !Path::new(&config_path).exists() {
                let default_conf = LucyosConfig::default();
                let toml = toml::to_string_pretty(&default_conf).expect("to serialize default config");
                if std::fs::write(&config_path, toml).is_ok() {
                    println!("[OK] Default config written: {config_path}");
                } else {
                    eprintln!("[FAIL] Could not write config: {config_path}");
                    any_fail = true;
                }
            } else {
                println!("[SKIP] Config exists: {config_path}");
            }

            // Step 4: Check for required dependencies
            let dependencies = ["curl", "tar"];
            println!("\nDependency check:");
            for dep in dependencies.iter() {
                match std::process::Command::new("which").arg(dep).output() {
                    Ok(output) if output.status.success() => {
                        println!(" [OK]   {dep}");
                    },
                    _ => {
                        println!(" [MISSING]   {dep}");
                        any_fail = true;
                    }
                }
            }
            println!("");
            if any_fail {
                println!("[WARN] Some steps failed or dependencies are missing. Please resolve before using 'lucyos generate'.");
            } else {
                println!("[SUCCESS] Lucyos environment is ready!");
            }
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
                            // Create output directory
                            let output_dir = format!("output/{}", pkg_info.name);
                            std::fs::create_dir_all(&output_dir).ok();
                            // Write PKGBUILD
                            std::fs::write(format!("{}/PKGBUILD", output_dir), &pkgbuild).ok();
                            // Write init script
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
