use std::path::Path;

pub fn run(directory: Option<String>) {
    let dir = directory.unwrap_or_else(|| "lucyos_data".to_string());
    let config_path = format!("{}/lucyos.toml", dir);
    let output_dir = format!("{}/output", dir);

    println!("Initializing Lucyos environment in directory: {}", dir);
    println!("");

    if std::fs::create_dir_all(&dir).is_ok() {
        println!("  [OK] Directory: {}", dir);
    } else {
        eprintln!("  [FAIL] Could not create/access: {}", dir);
    }

    if std::fs::create_dir_all(&output_dir).is_ok() {
        println!("  [OK] Output: {}", output_dir);
    } else {
        eprintln!("  [FAIL] Could not create: {}", output_dir);
    }

    let default_conf = crate::config::LucyosConfig::default();
    if !Path::new(&config_path).exists() {
        let toml = toml::to_string_pretty(&default_conf).expect("to serialize default config");
        if std::fs::write(&config_path, toml).is_ok() {
            println!("  [OK] Config: {}", config_path);
        } else {
            eprintln!("  [FAIL] Could not write: {}", config_path);
        }
    } else {
        println!("  [SKIP] Config exists: {}", config_path);
    }

    check_dependencies();
    print_config(&default_conf);
}

fn check_dependencies() {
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

    println!("\nDependency check:");
    let mut missing_count = 0;

    for (tool, desc) in dependencies.iter() {
        let found = std::process::Command::new("which")
            .arg(tool)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

        if found {
            println!("  [OK]     {:12} - {}", tool, desc);
        } else {
            println!("  [MISSING] {:12} - {}", tool, desc);
            missing_count += 1;
        }
    }
    println!("");

    if missing_count > 0 {
        println!(
            "[WARN] {} missing dependencies. Some features may not work.",
            missing_count
        );
    } else {
        println!("[SUCCESS] All dependencies found!");
    }
}

fn print_config(config: &crate::config::LucyosConfig) {
    println!("\nConfig fields:");
    println!("  output_dir:     {}", config.output_dir);
    println!("  source_dir:     {:?}", config.source_dir);
    println!("  log_dir:        {:?}", config.log_dir);
    println!("  jobs:           {:?}", config.jobs);
    println!("  parallel_build: {:?}", config.parallel_build);
    println!("\nRun 'lucyos generate' to create package scripts.");
}
