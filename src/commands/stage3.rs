use std::io::{self, BufRead};
use std::path::Path;

pub fn run() {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    let build_dir = format!("{}/LucyOS/build", home);
    let stage3_dir = format!("{}/stage3", build_dir);

    let project_root = std::env::current_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
        .to_string_lossy()
        .to_string();

    let output_dir = format!("{}/output", project_root);
    let stage3_tarball = format!("{}/lucyos-stage3.tar.xz", stage3_dir);

    println!("{}", "Creating stage3 tarball...");
    println!("  Build directory: {}", build_dir);
    println!("  Source: {}", output_dir);
    println!("  Target: {}", stage3_tarball);
    println!("");

    if !Path::new(&output_dir).exists() {
        eprintln!("  [FAIL] Output directory not found: {}", output_dir);
        eprintln!("  [INFO] Run 'lucyos generate' first to create packages.");
        return;
    }

    if let Err(e) = std::fs::create_dir_all(&stage3_dir) {
        eprintln!("  [FAIL] Failed to create directory: {}", e);
        return;
    }
    println!("  [OK] Created directory: {}", stage3_dir);

    if package_stage3(&output_dir, &stage3_tarball) {
        println!("");
        println!("  [OK] Stage3 tarball created: {}", stage3_tarball);
        println!("\nStage3 ready at:");
        println!("  {}", stage3_tarball);
        println!("\nTo extract:");
        println!("  tar -xJf {}", stage3_tarball);
    } else {
        eprintln!("  [FAIL] Failed to create stage3 tarball");
    }
}

fn package_stage3(source_dir: &str, tarball_path: &str) -> bool {
    println!("  [INFO] Packaging {} into stage3...", source_dir);

    let packages: Vec<_> = std::fs::read_dir(source_dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter(|e| e.path().is_dir())
                .collect()
        })
        .unwrap_or_default();

    println!("  [INFO] Found {} packages", packages.len());

    let output = std::process::Command::new("tar")
        .args(["-C", source_dir, "-cJf", tarball_path, "."])
        .output();

    match output {
        Ok(o) if o.status.success() => {
            if let Ok(meta) = std::fs::metadata(tarball_path) {
                let size_mb = meta.len() as f64 / 1_048_576.0;
                println!("  [INFO] Tarball size: {:.2} MB", size_mb);
            }
            true
        }
        Ok(o) => {
            eprintln!(
                "  [FAIL] tar failed: {}",
                String::from_utf8_lossy(&o.stderr)
            );
            false
        }
        Err(e) => {
            eprintln!("  [FAIL] tar error: {}", e);
            false
        }
    }
}
