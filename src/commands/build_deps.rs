use std::path::PathBuf;
use std::process::Command;

pub async fn run(
    file: Option<String>,
    dir: Option<String>,
    jobs: u32,
    from: Option<String>,
    to: Option<String>,
    stage3: bool,
    dry_run: bool,
) {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let build_dir = dir.unwrap_or_else(|| format!("{}/LucyOS/build", home));
    let dep_file = file.unwrap_or_else(|| format!("{}/dependencies.txt", build_dir));

    println!("{}", "=== Batch Package Builder ===");
    println!("  Dependency file: {}", dep_file);
    println!("  Build directory: {}", build_dir);
    println!("  Jobs: {}", jobs);
    if let Some(ref pkg) = from {
        println!("  Start from: {}", pkg);
    }
    if let Some(ref pkg) = to {
        println!("  Stop at: {}", pkg);
    }
    println!("  Dry run: {}", dry_run);
    println!("  Create stage3: {}", stage3);
    println!("");

    // Read dependency list
    let packages = match std::fs::read_to_string(&dep_file) {
        Ok(content) => {
            content.lines()
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .map(|line| line.trim().to_string())
                .collect::<Vec<String>>()
        }
        Err(e) => {
            eprintln!("  [FAIL] Failed to read dependency file: {}", e);
            eprintln!("  [INFO] Run 'lucyos resolve' first to generate dependencies");
            return;
        }
    };

    if packages.is_empty() {
        eprintln!("  [FAIL] No packages found in dependency file");
        return;
    }

    println!("  Total packages: {}", packages.len());
    println!("");

    if dry_run {
        println!("{}", "=== Build Order (Dry Run) ===");
        for (i, pkg) in packages.iter().enumerate() {
            println!("  {:3}. {}", i + 1, pkg);
        }
        println!("\nTo build, run without --dry-run");
        return;
    }

    // Create build directories
    if let Err(e) = std::fs::create_dir_all(&build_dir) {
        eprintln!("  [FAIL] Failed to create build directory: {}", e);
        return;
    }

    let logs_dir = format!("{}/logs", build_dir);
    let sources_dir = format!("{}/sources", build_dir);
    
    if let Err(e) = std::fs::create_dir_all(&logs_dir) {
        eprintln!("  [WARN] Failed to create logs directory: {}", e);
    }
    if let Err(e) = std::fs::create_dir_all(&sources_dir) {
        eprintln!("  [WARN] Failed to create sources directory: {}", e);
    }

    // Track build progress
    let progress_file = format!("{}/.build_progress", build_dir);
    let mut completed: std::collections::HashSet<String> = std::fs::read_to_string(&progress_file)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| l.to_string())
        .collect();

    // Determine start index
    let start_idx = if let Some(ref start_pkg) = from {
        packages.iter()
            .position(|p| p.contains(start_pkg) || p.ends_with(start_pkg))
            .unwrap_or(0)
    } else {
        0
    };

    // Determine end index
    let end_idx = if let Some(ref end_pkg) = to {
        packages.iter()
            .position(|p| p.contains(end_pkg) || p.ends_with(end_pkg))
            .unwrap_or(packages.len() - 1)
    } else {
        packages.len() - 1
    };

    println!("{}", "=== Building Packages ===");
    
    let mut success_count = 0;
    let mut fail_count = 0;
    let mut skip_count = 0;

    for (i, pkg) in packages.iter().enumerate() {
        if i < start_idx {
            skip_count += 1;
            continue;
        }
        if i > end_idx {
            break;
        }

        let pkg_name = pkg.split('/').last().unwrap_or(pkg);
        
        // Skip if already built
        if completed.contains(pkg) {
            println!("  [{:3}/{}] SKIP {} (already built)", i + 1, packages.len(), pkg_name);
            skip_count += 1;
            continue;
        }

        println!("  [{:3}/{}] BUILD {}", i + 1, packages.len(), pkg);

        // Try to build package
        match build_package(pkg, &build_dir, jobs).await {
            true => {
                success_count += 1;
                completed.insert(pkg.clone());
                
                // Update progress file
                let _ = std::fs::write(&progress_file, completed.iter().cloned().collect::<Vec<_>>().join("\n"));
                
                println!("        ✓ Success");
            }
            false => {
                fail_count += 1;
                eprintln!("        ✗ Failed");
                
                // Ask whether to continue
                println!("\n  Build failed. Continue with next package? [y/N]");
                let mut input = String::new();
                if std::io::stdin().read_line(&mut input).is_ok() {
                    if !input.trim().eq_ignore_ascii_case("y") {
                        println!("  Build aborted by user");
                        break;
                    }
                }
            }
        }
    }

    println!("\n{}", "=== Build Summary ===");
    println!("  Total: {}", packages.len());
    println!("  Success: {}", success_count);
    println!("  Failed: {}", fail_count);
    println!("  Skipped: {}", skip_count);

    if stage3 && fail_count == 0 {
        println!("\n{}", "=== Creating Stage3 Tarball ===");
        create_stage3_tarball(&build_dir);
    }

    if fail_count > 0 {
        std::process::exit(1);
    }
}

async fn build_package(pkg: &str, build_dir: &str, jobs: u32) -> bool {
    let pkg_name = pkg.split('/').last().unwrap_or(pkg);
    let pkg_dir = format!("{}/packages/{}", build_dir, pkg_name);
    let script_path = format!("{}/init.sh", pkg_dir);
    let log_path = format!("{}/logs/{}.log", build_dir, pkg_name);

    // Check if build script exists
    if !std::path::Path::new(&script_path).exists() {
        // Try to find in output directory (from lucyos generate)
        let alt_script = format!("output/{}/init.sh", pkg_name);
        if std::path::Path::new(&alt_script).exists() {
            return execute_build_script(&alt_script, &log_path, jobs).await;
        }

        eprintln!("        [WARN] No build script found for {}", pkg_name);
        eprintln!("        [INFO] Run 'lucyos generate' to create build scripts");
        
        // For now, skip packages without build scripts
        // In the future, we could try to fetch from BLFS
        return true;
    }

    execute_build_script(&script_path, &log_path, jobs).await
}

async fn execute_build_script(script_path: &str, log_path: &str, jobs: u32) -> bool {
    let log_file = match std::fs::File::create(log_path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("        [WARN] Failed to create log file: {}", e);
            return false;
        }
    };

    let result = Command::new("bash")
        .arg(script_path)
        .env("JOBS", jobs.to_string())
        .env("MAKEFLAGS", format!("-j{}", jobs))
        .current_dir(std::path::Path::new(script_path).parent().unwrap())
        .output();

    match result {
        Ok(output) => {
            // Save output to log
            let _ = std::fs::write(log_path, &output.stdout);
            let _ = std::fs::write(format!("{}.err", log_path), &output.stderr);
            
            output.status.success()
        }
        Err(e) => {
            eprintln!("        [FAIL] Failed to execute script: {}", e);
            false
        }
    }
}

fn create_stage3_tarball(build_dir: &str) {
    let rootfs = format!("{}/rootfs", build_dir);
    let tarball = format!("{}/lucyos-stage3-{}.tar.xz", 
        build_dir,
        chrono::Local::now().format("%Y%m%d")
    );

    if !std::path::Path::new(&rootfs).exists() {
        eprintln!("  [WARN] Rootfs not found: {}", rootfs);
        return;
    }

    let result = Command::new("tar")
        .args([
            "-C", &rootfs,
            "-cJf", &tarball,
            "--exclude=proc/*",
            "--exclude=sys/*",
            "--exclude=dev/*",
            "--exclude=run/*",
            "--exclude=tmp/*",
            "."
        ])
        .status();

    match result {
        Ok(s) if s.success() => {
            if let Ok(meta) = std::fs::metadata(&tarball) {
                let size_mb = meta.len() as f64 / 1_048_576.0;
                println!("  [OK] Stage3 tarball created: {}", tarball);
                println!("  [INFO] Size: {:.2} MB", size_mb);
            }
        }
        _ => {
            eprintln!("  [FAIL] Failed to create stage3 tarball");
        }
    }
}
