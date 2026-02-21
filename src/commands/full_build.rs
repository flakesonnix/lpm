use std::path::PathBuf;
use std::process::Command;

pub async fn run(dir: Option<String>, jobs: u32, stage: String, skip_download: bool) {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let build_dir = dir.unwrap_or_else(|| format!("{}/LucyOS/build", home));
    let sources_dir = format!("{}/sources", build_dir);
    
    println!("{}", "╔══════════════════════════════════════════════════════════════╗");
    println!("║           LucyOS Full Build - Download, Generate, Build      ║");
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
        
        println!("  Found {} sources\n", sources.len());
        
        let mut downloaded = 0;
        let mut skipped = 0;
        let mut failed = 0;
        
        for (i, url) in sources.iter().enumerate() {
            let filename = url.split('/').last().unwrap_or("unknown");
            let dest_path = format!("{}/{}", sources_dir, filename);
            
            if std::path::Path::new(&dest_path).exists() {
                skipped += 1;
                continue;
            }
            
            print!("\r  [{}/{}] Downloading {}...", i + 1, sources.len(), filename);
            use std::io::Write;
            std::io::stdout().flush().ok();
            
            match download_file(url, &dest_path).await {
                Ok(_) => downloaded += 1,
                Err(_) => failed += 1,
            }
        }
        
        println!("\n\n  Downloaded: {}, Skipped: {}, Failed: {}\n", downloaded, skipped, failed);
    } else {
        println!("{}", "=== Step 1/3: Skipping Download ===\n");
    }

    // ===== STEP 2: Generate Scripts =====
    println!("{}", "=== Step 2/3: Generating Build Scripts ===");
    
    let index_url = "https://linuxfromscratch.org/~thomas/multilib-m32/index.html";
    println!("  Fetching package list...\n");
    
    match crate::package_list::get_package_list(index_url).await {
        Ok(packages) => {
            println!("  Found {} packages\n", packages.len());
            
            let output_dir = PathBuf::from("output");
            std::fs::create_dir_all(&output_dir).ok();
            
            let mut generated = 0;
            for pkg_info in &packages {
                if let Some(pkg) = process_package(pkg_info).await {
                    let (init_script, pkgbuild) = pkg.generate_all();
                    let pkg_dir = output_dir.join(&pkg_info.name);
                    std::fs::create_dir_all(&pkg_dir).ok();
                    std::fs::write(pkg_dir.join("PKGBUILD"), &pkgbuild).ok();
                    std::fs::write(pkg_dir.join("init.sh"), &init_script).ok();
                    generated += 1;
                }
            }
            
            println!("  Generated {} build scripts\n", generated);
        }
        Err(e) => {
            eprintln!("  [FAIL] Failed to generate scripts: {}", e);
            return;
        }
    }

    // ===== STEP 3: Build =====
    println!("{}", "=== Step 3/3: Building Packages ===");
    
    // Detect privilege escalation
    let config_path = PathBuf::from(format!("{}/.config/lucyos/lucyos.conf", home));
    let priv_esc = crate::privilege::get_or_prompt(&config_path);
    
    println!("  Privilege escalation: {}\n", priv_esc.as_str());
    
    // Create build directories
    let dirs = [&build_dir, &format!("{}/rootfs", build_dir), &format!("{}/lfs", build_dir)];
    for d in &dirs {
        if let Err(e) = std::fs::create_dir_all(d) {
            eprintln!("  [FAIL] Failed to create {}: {}", d, e);
            return;
        }
    }

    // Build packages based on stage
    let stages: Vec<(&str, Vec<(&str, &str)>)> = match stage.as_str() {
        "cross" => vec![("Cross Toolchain", vec![
            ("binutils-pass1", "Binutils - Pass 1"),
            ("gcc-pass1", "GCC - Pass 1"),
            ("linux-headers", "Linux API Headers"),
            ("glibc", "Glibc"),
            ("gcc-libstdc++", "Libstdc++"),
        ])],
        "temp" => vec![("Temporary Tools", vec![
            ("m4", "M4"), ("ncurses", "Ncurses"), ("bash", "Bash"),
            ("coreutils", "Coreutils"), ("diffutils", "Diffutils"),
            ("file", "File"), ("findutils", "Findutils"), ("gawk", "Gawk"),
            ("grep", "Grep"), ("gzip", "Gzip"), ("make", "Make"),
            ("patch", "Patch"), ("sed", "Sed"), ("tar", "Tar"), ("xz", "Xz"),
            ("binutils-pass2", "Binutils - Pass 2"),
            ("gcc-pass2", "GCC - Pass 2"),
        ])],
        "all" => vec![
            ("Cross Toolchain", vec![
                ("binutils-pass1", "Binutils - Pass 1"),
                ("gcc-pass1", "GCC - Pass 1"),
                ("linux-headers", "Linux API Headers"),
                ("glibc", "Glibc"),
                ("gcc-libstdc++", "Libstdc++"),
            ]),
            ("Temporary Tools", vec![
                ("m4", "M4"), ("ncurses", "Ncurses"), ("bash", "Bash"),
                ("coreutils", "Coreutils"), ("gzip", "Gzip"), ("make", "Make"),
            ]),
            ("Final System", vec![
                ("man-pages", "Man-pages"), ("iana-etc", "Iana-Etc"),
                ("glibc", "Glibc"), ("zlib", "Zlib"), ("bzip2", "Bzip2"),
                ("bash", "Bash"), ("gcc", "GCC"),
            ]),
        ],
        _ => {
            eprintln!("  [FAIL] Unknown stage: {}", stage);
            return;
        }
    };

    let lucyos_pkgs = format!("{}/packages", build_dir);
    let mut success = 0;
    let mut fail = 0;
    
    for (stage_name, packages) in &stages {
        println!("\n  {}", stage_name);
        println!("  {}", "─".repeat(40));
        
        for (pkg, name) in packages {
            print!("    Building {}...", name);
            use std::io::Write;
            std::io::stdout().flush().ok();
            
            if build_package(pkg, &build_dir, &sources_dir, &lucyos_pkgs, jobs) {
                println!(" ✓");
                success += 1;
            } else {
                println!(" ✗");
                fail += 1;
            }
        }
    }

    // Create stage3 tarball
    println!("\n{}", "=== Creating Stage3 Tarball ===");
    let tarball = format!("{}/lucyos-stage3-{}.tar.xz", build_dir, chrono::Local::now().format("%Y%m%d"));
    
    let result = Command::new("tar")
        .args(["-C", &format!("{}/rootfs", build_dir), "-cJf", &tarball, "."])
        .status();
    
    match result {
        Ok(s) if s.success() => {
            if let Ok(meta) = std::fs::metadata(&tarball) {
                let size_mb = meta.len() as f64 / 1_048_576.0;
                println!("  Stage3 tarball: {}", tarball);
                println!("  Size: {:.2} MB", size_mb);
            }
        }
        _ => println!("  [WARN] Could not create tarball (rootfs may be empty)"),
    }

    // Summary
    println!("\n{}", "╔══════════════════════════════════════════════════════════════╗");
    println!("║                      Build Complete                          ║");
    println!("╚══════════════════════════════════════════════════════════════╝");
    println!("\n  Success: {}  |  Failed: {}", success, fail);
    println!("  Build dir: {}\n", build_dir);
}

fn build_package(name: &str, build_dir: &str, sources_dir: &str, lucyos_pkgs: &str, jobs: u32) -> bool {
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let script_path = cwd.join("output").join(name).join("init.sh");
    
    if !script_path.exists() {
        return true; // Skip silently
    }
    
    let result = Command::new("bash")
        .arg(&script_path)
        .env("SOURCES", sources_dir)
        .env("ROOTFS", format!("{}/rootfs", build_dir))
        .env("LUCYOS_PKGS", lucyos_pkgs)
        .env("JOBS", jobs.to_string())
        .current_dir(build_dir)
        .status();
    
    matches!(result, Ok(s) if s.success())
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
