use std::path::PathBuf;
use std::process::Command;

pub async fn run(dir: Option<String>, jobs: u32, stage: String, skip_download: bool) {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let build_dir = dir.unwrap_or_else(|| format!("{}/LPM/build", home));
    let sources_dir = format!("{}/sources", build_dir);
    
    println!("{}", "╔══════════════════════════════════════════════════════════════╗");
    println!("║           LPM Full Build - Download, Generate, Build      ║");
    println!("╚══════════════════════════════════════════════════════════════╝");
    println!("");
    println!("  Build directory: {}", build_dir);
    println!("  Jobs: {}", jobs);
    println!("  Stage: {}", stage);
    println!("  Skip download: {}", skip_download);
    println!("");

    // ===== STEP 1: Download Sources =====
    if !skip_download {
        println!("{}", "=== Step 1/3: Downloading Sources ===");
        
        if let Err(e) = std::fs::create_dir_all(&sources_dir) {
            eprintln!("  [FAIL] Failed to create sources directory: {}", e);
            return;
        }
        
        let wget_list_url = "https://linuxfromscratch.org/mlfs/view/dev/wget-list-systemd";
        println!("  Fetching wget list from MLFS...\n");
        
        let sources = match fetch_wget_list(wget_list_url).await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("  [FAIL] Failed to fetch wget list: {}", e);
                return;
            }
        };
        
        let total = sources.len();
        println!("  Found {} sources\n", total);
        
        let mut downloaded = 0;
        let mut skipped = 0;
        let mut failed = 0;
        
        for (i, url) in sources.iter().enumerate() {
            let filename = url.split('/').last().unwrap_or("unknown");
            let dest_path = format!("{}/{}", sources_dir, filename);
            
            // Progress bar
            let pct = ((i + 1) * 100) / total;
            let bar = "█".repeat(pct / 5);
            let empty = "░".repeat(20 - pct / 5);
            
            if std::path::Path::new(&dest_path).exists() {
                skipped += 1;
                print!("\r  [{}/{}] [{}{}] {:3}% SKIP: {}", 
                    i + 1, total, bar, empty, pct, truncate(filename, 30));
            } else {
                print!("\r  [{}/{}] [{}{}] {:3}% GET:  {}", 
                    i + 1, total, bar, empty, pct, truncate(filename, 30));
                
                match download_file(url, &dest_path).await {
                    Ok(_) => {
                        downloaded += 1;
                    }
                    Err(_) => {
                        failed += 1;
                    }
                }
            }
            use std::io::Write;
            std::io::stdout().flush().ok();
        }
        
        println!("\n\n  ✓ Downloaded: {}  ⊘ Skipped: {}  ✗ Failed: {}\n", downloaded, skipped, failed);
    } else {
        println!("{}", "=== Step 1/3: Skipping Download ===\n");
    }

    // ===== STEP 2: Generate Scripts =====
    println!("{}", "=== Step 2/3: Generating Build Scripts ===");
    
    let index_url = "https://linuxfromscratch.org/~thomas/multilib-m32/index.html";
    println!("  Fetching package list...\n");
    
    match crate::package_list::get_package_list(index_url).await {
        Ok(packages) => {
            let total = packages.len();
            println!("  Found {} packages\n", total);
            
            let output_dir = PathBuf::from("output");
            std::fs::create_dir_all(&output_dir).ok();
            
            let mut generated = 0;
            for (i, pkg_info) in packages.iter().enumerate() {
                let pct = ((i + 1) * 100) / total;
                let bar = "█".repeat(pct / 5);
                let empty = "░".repeat(20 - pct / 5);
                
                print!("\r  [{}/{}] [{}{}] {:3}% Generating: {}", 
                    i + 1, total, bar, empty, pct, truncate(&pkg_info.name, 30));
                use std::io::Write;
                std::io::stdout().flush().ok();
                
                if let Some(pkg) = process_package(pkg_info).await {
                    let (init_script, pkgbuild) = pkg.generate_all();
                    let pkg_dir = output_dir.join(&pkg_info.name);
                    std::fs::create_dir_all(&pkg_dir).ok();
                    std::fs::write(pkg_dir.join("PKGBUILD"), &pkgbuild).ok();
                    std::fs::write(pkg_dir.join("init.sh"), &init_script).ok();
                    generated += 1;
                }
            }
            
            println!("\n\n  ✓ Generated {} build scripts\n", generated);
        }
        Err(e) => {
            eprintln!("  [FAIL] Failed to generate scripts: {}", e);
            return;
        }
    }

    // ===== STEP 3: Build =====
    println!("{}", "=== Step 3/3: Building Packages ===");
    
    let config_path = PathBuf::from(format!("{}/.config/lpm/lpm.conf", home));
    let _priv_esc = crate::privilege::get_or_prompt(&config_path);
    
    // Create build directories
    let dirs = [&build_dir, &format!("{}/rootfs", build_dir), &format!("{}/lfs", build_dir)];
    for d in &dirs {
        if let Err(e) = std::fs::create_dir_all(d) {
            eprintln!("  [FAIL] Failed to create {}: {}", d, e);
            return;
        }
    }

    // Package list with sources mapping
    let packages = get_package_list(&stage);
    let total = packages.len();
    let lpm_pkgs = format!("{}/packages", build_dir);
    let mut success = 0;
    let mut fail = 0;
    
    println!("");
    
    for (i, (pkg, name, source)) in packages.iter().enumerate() {
        let pct = ((i + 1) * 100) / total;
        let bar = "█".repeat(pct / 5);
        let empty = "░".repeat(20 - pct / 5);
        
        print!("\r  [{}/{}] [{}{}] {:3}% Building: {}", 
            i + 1, total, bar, empty, pct, truncate(name, 30));
        use std::io::Write;
        std::io::stdout().flush().ok();
        
        if build_package(pkg, &build_dir, &sources_dir, &lpm_pkgs, jobs, source) {
            success += 1;
        } else {
            fail += 1;
        }
    }

    // Create stage3 tarball
    println!("\n\n{}", "=== Creating Stage3 Tarball ===");
    let tarball = format!("{}/lpm-stage3-{}.tar.xz", build_dir, chrono::Local::now().format("%Y%m%d"));
    
    let rootfs = format!("{}/rootfs", build_dir);
    if std::path::Path::new(&rootfs).exists() {
        let _ = Command::new("tar")
            .args(["-C", &rootfs, "-cJf", &tarball, "."])
            .status();
        
        if let Ok(meta) = std::fs::metadata(&tarball) {
            let size_mb = meta.len() as f64 / 1_048_576.0;
            println!("  ✓ {}", tarball);
            println!("  Size: {:.2} MB\n", size_mb);
        }
    } else {
        println!("  ⊘ Rootfs empty, skipping tarball\n");
    }

    // Summary
    println!("{}", "╔══════════════════════════════════════════════════════════════╗");
    println!("║                      Build Complete                          ║");
    println!("╚══════════════════════════════════════════════════════════════╝");
    println!("\n  ✓ Success: {}  |  ✗ Failed: {}", success, fail);
    println!("  Build dir: {}\n", build_dir);
}

fn get_package_list(stage: &str) -> Vec<(&'static str, &'static str, &'static str)> {
    match stage {
        "cross" => vec![
            ("binutils-pass1", "Binutils", "binutils"),
            ("gcc-pass1", "GCC", "gcc"),
            ("linux-headers", "Linux Headers", "linux"),
            ("glibc", "Glibc", "glibc"),
        ],
        _ => vec![
            ("binutils-pass1", "Binutils", "binutils"),
            ("gcc-pass1", "GCC", "gcc"),
            ("linux-headers", "Linux Headers", "linux"),
            ("glibc", "Glibc", "glibc"),
            ("m4", "M4", "m4"),
            ("ncurses", "Ncurses", "ncurses"),
            ("bash", "Bash", "bash"),
            ("coreutils", "Coreutils", "coreutils"),
            ("gzip", "Gzip", "gzip"),
            ("make", "Make", "make"),
        ],
    }
}

fn build_package(name: &str, build_dir: &str, sources_dir: &str, lpm_pkgs: &str, jobs: u32, source: &str) -> bool {
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let script_path = cwd.join("output").join(name).join("init.sh");
    
    // Find and extract source
    if let Ok(entries) = std::fs::read_dir(sources_dir) {
        for entry in entries.flatten() {
            let filename = entry.file_name().to_string_lossy().to_string();
            if filename.contains(source) {
                let pkg_dir = format!("{}/{}", lpm_pkgs, name);
                let src_dir = format!("{}/src", pkg_dir);
                
                // Create package directory
                let _ = std::fs::create_dir_all(&src_dir);
                let _ = std::fs::create_dir_all(format!("{}/build", pkg_dir));
                
                // Extract source
                let src_path = entry.path();
                let _ = Command::new("tar")
                    .args(["-xf", &src_path.to_string_lossy(), "-C", &src_dir])
                    .status();
                break;
            }
        }
    }
    
    if !script_path.exists() {
        return true;
    }
    
    let result = Command::new("bash")
        .arg(&script_path)
        .env("SOURCES", sources_dir)
        .env("ROOTFS", format!("{}/rootfs", build_dir))
        .env("LPM_PKGS", lpm_pkgs)
        .env("JOBS", jobs.to_string())
        .current_dir(build_dir)
        .status();
    
    matches!(result, Ok(s) if s.success())
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() > max {
        format!("{}...", &s[..max-3])
    } else {
        s.to_string()
    }
}

async fn fetch_wget_list(url: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let content = crate::html::get(url).await?;
    Ok(content.lines()
        .filter(|l| l.starts_with("http"))
        .map(|l| l.trim().to_string())
        .collect())
}

async fn download_file(url: &str, dest: &str) -> Result<(), Box<dyn std::error::Error>> {
    let response = reqwest::get(url).await?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()).into());
    }
    std::fs::write(dest, response.bytes().await?)?;
    Ok(())
}

async fn process_package(pkg_info: &crate::package_list::PackageInfo) -> Option<crate::parser::Package> {
    let mut prepare_host = Vec::new();
    let mut temp_tools = Vec::new();
    let mut package = Vec::new();
    
    if let Some(ref url) = pkg_info.prepare_host {
        prepare_host = crate::scraper::scrape_commands(url, "pre.userinput").await.unwrap_or_default();
    }
    if let Some(ref url) = pkg_info.temp_tools {
        temp_tools = crate::scraper::scrape_commands(url, "pre.userinput").await.unwrap_or_default();
    }
    if let Some(ref url) = pkg_info.package {
        package = crate::scraper::scrape_commands(url, "pre.userinput").await.unwrap_or_default();
    }
    
    if prepare_host.is_empty() && temp_tools.is_empty() && package.is_empty() {
        return None;
    }
    
    let mut pkg = crate::parser::Package::new(&pkg_info.name, "1.0.0");
    if !prepare_host.is_empty() {
        pkg.add_stage(crate::parser::BuildStage::PrepareHost, prepare_host);
    }
    if !temp_tools.is_empty() {
        pkg.add_stage(crate::parser::BuildStage::TempTools, temp_tools);
    }
    if !package.is_empty() {
        pkg.add_stage(crate::parser::BuildStage::Package, package);
    }
    
    Some(pkg)
}
