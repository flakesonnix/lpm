use crate::useflags::{UseConfig, UseFlagState};
use std::path::PathBuf;

pub fn run(list: bool, enable: Option<String>, disable: Option<String>, package: Option<String>) {
    let config_file = get_config_path();

    if let Some(parent) = config_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let mut config = match UseConfig::from_file(&config_file) {
        Ok(c) => c,
        Err(_) => UseConfig::new(),
    };

    if list {
        print_config(&config, &config_file);
        return;
    }

    if let Some(flag) = enable {
        config.set_flag(&flag, UseFlagState::On);
        save_config(&config, &config_file, &format!("Enabled: {}", flag));
        return;
    }

    if let Some(flag) = disable {
        config.set_flag(&flag, UseFlagState::Off);
        save_config(&config, &config_file, &format!("Disabled: {}", flag));
        return;
    }

    if let Some(pkg_flags) = package {
        let parts: Vec<&str> = pkg_flags.splitn(2, ':').collect();
        if parts.len() != 2 {
            eprintln!("Format: package:flag1,flag2,-flag3");
            return;
        }
        let flags: Vec<String> = parts[1].split(',').map(|s| s.trim().to_string()).collect();
        config.set_package_flag(parts[0], flags);
        save_config(
            &config,
            &config_file,
            &format!("Set flags for {}", parts[0]),
        );
        return;
    }

    print_config(&config, &config_file);
}

fn get_config_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
    PathBuf::from(format!("{}/.config/lpm/lpm.conf", home))
}

fn print_config(config: &UseConfig, path: &PathBuf) {
    println!("Config: {}", path.display());
    println!("\nUSE Flags:");
    for (flag, state) in config.list_flags() {
        let status = match state {
            UseFlagState::On => "✓",
            UseFlagState::Off => "✗",
        };
        println!("  {} {}", status, flag);
    }
}

fn save_config(config: &UseConfig, path: &PathBuf, msg: &str) {
    match config.save_to_file(path) {
        Ok(_) => println!("{}", msg),
        Err(e) => eprintln!("Failed to save: {}", e),
    }
}
