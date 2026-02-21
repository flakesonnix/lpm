use crate::useflags::{UseConfig, UseFlagState};
use std::path::PathBuf;

pub fn run(
    list: bool,
    enable: Option<String>,
    disable: Option<String>,
    package: Option<String>,
    config_path: Option<String>,
) {
    let config_file = config_path.map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
        PathBuf::from(format!("{}/.config/lucyos/lucyos.conf", home))
    });

    // Ensure parent directory exists
    if let Some(parent) = config_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let mut config = match UseConfig::from_file(&config_file) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[WARN] Failed to load USE config: {}", e);
            eprintln!(
                "[INFO] Creating default configuration at: {:?}",
                config_file
            );

            let mut default_config = UseConfig::new();
            if let Err(e) = default_config.save_to_file(&config_file) {
                eprintln!("[FAIL] Failed to create default config: {}", e);
                std::process::exit(1);
            }
            default_config
        }
    };

    if list {
        println!("{}", "=== USE Flags ===");
        println!("Config file: {:?}\n", config_file);

        let flags = config.list_flags();
        for (flag, state) in flags {
            let status = match state {
                UseFlagState::On => "\x1b[32mON\x1b[0m",
                UseFlagState::Off => "\x1b[31mOFF\x1b[0m",
            };
            println!("  {:20} {}", flag, status);
        }

        println!("\nTotal: {} flags", config.list_flags().len());
        return;
    }

    if let Some(flag) = enable {
        config.set_flag(&flag, UseFlagState::On);
        match config.save_to_file(&config_file) {
            Ok(_) => println!("[OK] Enabled USE flag: {}", flag),
            Err(e) => eprintln!("[FAIL] Failed to save config: {}", e),
        }
        return;
    }

    if let Some(flag) = disable {
        config.set_flag(&flag, UseFlagState::Off);
        match config.save_to_file(&config_file) {
            Ok(_) => println!("[OK] Disabled USE flag: {}", flag),
            Err(e) => eprintln!("[FAIL] Failed to save config: {}", e),
        }
        return;
    }

    if let Some(pkg_flags) = package {
        let parts: Vec<&str> = pkg_flags.splitn(2, ':').collect();
        if parts.len() != 2 {
            eprintln!("[FAIL] Invalid format. Use: package:flag1,flag2,-flag3");
            std::process::exit(1);
        }

        let package = parts[0];
        let flags: Vec<String> = parts[1].split(',').map(|s| s.trim().to_string()).collect();

        config.set_package_flag(package, flags);
        match config.save_to_file(&config_file) {
            Ok(_) => println!(
                "[OK] Set USE flags for {}: {:?}",
                package,
                config.get_package_flags(package)
            ),
            Err(e) => eprintln!("[FAIL] Failed to save config: {}", e),
        }
        return;
    }

    // No arguments, show help
    println!("Usage:");
    println!("  lucyos useflags --list                    List all USE flags");
    println!("  lucyos useflags --enable FLAG             Enable a flag");
    println!("  lucyos useflags --disable FLAG            Disable a flag");
    println!("  lucyos useflags --package PKG:FLAGS       Set package flags");
    println!("");
    println!("Examples:");
    println!("  lucyos useflags --enable pulseaudio");
    println!("  lucyos useflags --disable test");
    println!("  lucyos useflags --package firefox:gtk3,-test,-optional");
}
