pub mod download;
pub mod generate;
pub mod build;

use colored::Colorize;
use dialoguer::{Input, Select};
use std::path::Path;
use std::fs::File;

pub async fn run(dir: Option<String>, jobs: Option<u32>, stage: String, skip_download: bool, create_stage3_flag: bool) {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let build_dir = dir.unwrap_or_else(|| format!("{}/LPM/build", home));
    let sources_dir = format!("{}/sources", build_dir);
    let logs_dir = format!("{}/logs", build_dir);
    let lpm_pkgs = format!("{}/packages", build_dir);
    
    let jobs = jobs.unwrap_or_else(|| prompt_jobs());
    let stage = if stage == "all" { prompt_stage() } else { stage };
    
    print_header(&build_dir, jobs, &stage, skip_download);
    
    for d in [&build_dir, &format!("{}/rootfs", build_dir), &format!("{}/lfs", build_dir), &logs_dir, &lpm_pkgs] {
        if let Err(e) = std::fs::create_dir_all(d) {
            eprintln!("{} Failed to create {}: {}", "✗".red(), d, e);
            return;
        }
    }

    if !skip_download {
        println!("\n{}", "Step 1/3: Downloading Sources".cyan().bold());
        if let Err(e) = download::run(&sources_dir).await {
            eprintln!("{} Download failed: {}", "✗".red(), e);
            return;
        }
    } else {
        println!("\n{}", "Step 1/3: Skipping Download".dimmed());
    }

    println!("\n{}", "Step 2/3: Generating Build Scripts".cyan().bold());
    if let Err(e) = generate::run().await {
        eprintln!("{} Generation failed: {}", "✗".red(), e);
        return;
    }

    println!("\n{}", "Step 3/3: Building Packages".cyan().bold());
    let (success, fail) = build::run(&build_dir, &sources_dir, &lpm_pkgs, &logs_dir, jobs, &stage).await;

    if create_stage3_flag {
        create_stage3(&build_dir);
    }
    print_summary(success, fail, &build_dir);
}

fn prompt_jobs() -> u32 {
    let cpu_count = num_cpus::get() as u32;
    
    println!("\n{}", "Configure Build Threads".cyan().bold());
    println!("  {} CPU cores detected", cpu_count);
    
    let input: String = Input::new()
        .with_prompt("Number of threads")
        .default(cpu_count.to_string())
        .show_default(true)
        .interact_text()
        .unwrap_or_else(|_| cpu_count.to_string());
    
    input.parse().unwrap_or(cpu_count)
}

fn prompt_stage() -> String {
    println!("\n{}", "Select Build Stage".cyan().bold());
    
    let stages = vec![
        "all - Complete build (cross + temp + chroot + final)",
        "cross - Cross toolchain only",
        "temp - Temporary tools only",
        "chroot - Chroot environment only",
        "final - Final system only",
    ];
    
    let selection = Select::new()
        .with_prompt("Build stage")
        .default(0)
        .items(&stages)
        .interact()
        .unwrap_or(0);
    
    match selection {
        0 => "all",
        1 => "cross",
        2 => "temp",
        3 => "chroot",
        4 => "final",
        _ => "all",
    }.to_string()
}

fn print_header(build_dir: &str, jobs: u32, stage: &str, skip_download: bool) {
    println!("\n{}", "  LPM Full Build  ".black().on_cyan().bold());
    println!();
    println!("  {}: {}", "Build dir".dimmed(), build_dir.white());
    println!("  {}: {}", "Jobs".dimmed(), jobs.to_string().white());
    println!("  {}: {}", "Stage".dimmed(), stage.white());
    println!("  {}: {}", "Skip download".dimmed(), skip_download.to_string().white());
}

fn create_stage3(build_dir: &str) {
    println!("\n{}", "Creating Stage3 Tarball".cyan().bold());
    let tarball_path = format!("{}/lpm-stage3-{}.tar.xz", build_dir, chrono::Local::now().format("%Y%m%d"));
    let rootfs_path = format!("{}/rootfs", build_dir);
    let rootfs = Path::new(&rootfs_path);
    
    if !rootfs.exists() {
        println!("  {} Rootfs empty, skipping", "⊘".dimmed());
        return;
    }
    
    let file = match File::create(&tarball_path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("  {} Failed to create tarball: {}", "✗".red(), e);
            return;
        }
    };
    
    let encoder = xz2::write::XzEncoder::new(file, 6);
    let mut ar = tar::Builder::new(encoder);
    
    if let Err(e) = ar.append_dir_all(".", rootfs) {
        eprintln!("  {} Failed to archive rootfs: {}", "✗".red(), e);
        return;
    }
    
    if let Err(e) = ar.finish() {
        eprintln!("  {} Failed to finalize tarball: {}", "✗".red(), e);
        return;
    }
    
    if let Ok(meta) = std::fs::metadata(&tarball_path) {
        let size_mb = meta.len() as f64 / 1_048_576.0;
        println!("  {} {} ({:.2} MB)", "✓".green(), tarball_path, size_mb);
    }
}

fn print_summary(success: usize, fail: usize, build_dir: &str) {
    println!("\n{}", "  Build Complete  ".black().on_green().bold());
    println!("\n  {} {}  |  {} {}", 
        "✓".green(), 
        format!("Success: {}", success).green(),
        if fail > 0 { "✗".red() } else { "✓".green() },
        format!("Failed: {}", fail).white()
    );
    println!("  {}: {}\n", "Build dir".dimmed(), build_dir.white());
}
