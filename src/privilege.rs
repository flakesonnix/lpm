use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PrivilegeEscalation {
    Sudo,
    Doas,
    None,
}

#[allow(dead_code)]
impl PrivilegeEscalation {
    pub fn command(&self) -> Option<&'static str> {
        match self {
            PrivilegeEscalation::Sudo => Some("sudo"),
            PrivilegeEscalation::Doas => Some("doas"),
            PrivilegeEscalation::None => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            PrivilegeEscalation::Sudo => "sudo",
            PrivilegeEscalation::Doas => "doas",
            PrivilegeEscalation::None => "none",
        }
    }
}

pub fn detect() -> PrivilegeEscalation {
    let sudo_exists = Command::new("which")
        .arg("sudo")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    let doas_exists = Command::new("which")
        .arg("doas")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    match (sudo_exists, doas_exists) {
        (true, false) => PrivilegeEscalation::Sudo,
        (false, true) => PrivilegeEscalation::Doas,
        (true, true) => PrivilegeEscalation::Sudo, // Default to sudo if both exist
        (false, false) => PrivilegeEscalation::None,
    }
}

pub fn prompt_and_save(config_path: &Path) -> PrivilegeEscalation {
    let detected = detect();

    // If only one is available, use it automatically
    match detected {
        PrivilegeEscalation::Sudo => {
            println!("[INFO] Detected sudo, using it for privileged operations");
            save_preference(config_path, PrivilegeEscalation::Sudo);
            return PrivilegeEscalation::Sudo;
        }
        PrivilegeEscalation::Doas => {
            println!("[INFO] Detected doas, using it for privileged operations");
            save_preference(config_path, PrivilegeEscalation::Doas);
            return PrivilegeEscalation::Doas;
        }
        PrivilegeEscalation::None => {
            eprintln!("[WARN] Neither sudo nor doas found");
            eprintln!("[WARN] Some operations may require root privileges");
            return PrivilegeEscalation::None;
        }
    }
}

pub fn save_preference(config_path: &Path, priv_esc: PrivilegeEscalation) {
    if let Some(parent) = config_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let content = format!("privilege_escalation = {}\n", priv_esc.as_str());
    let _ = std::fs::write(config_path, content);
}

pub fn load_preference(config_path: &Path) -> PrivilegeEscalation {
    if !config_path.exists() {
        return detect();
    }

    if let Ok(content) = std::fs::read_to_string(config_path) {
        for line in content.lines() {
            if line.starts_with("privilege_escalation") {
                if let Some(value) = line.split('=').nth(1) {
                    let value = value.trim();
                    return match value {
                        "sudo" => PrivilegeEscalation::Sudo,
                        "doas" => PrivilegeEscalation::Doas,
                        _ => PrivilegeEscalation::None,
                    };
                }
            }
        }
    }

    detect()
}

pub fn get_or_prompt(config_path: &Path) -> PrivilegeEscalation {
    if config_path.exists() {
        load_preference(config_path)
    } else {
        prompt_and_save(config_path)
    }
}

#[allow(dead_code)]
pub fn run_command(priv_esc: PrivilegeEscalation, args: &[&str]) -> Result<(), String> {
    match priv_esc {
        PrivilegeEscalation::Sudo | PrivilegeEscalation::Doas => {
            let cmd = priv_esc.command().unwrap();
            let status = Command::new(cmd)
                .args(args)
                .status()
                .map_err(|e| format!("Failed to execute {} {:?}: {}", cmd, args, e))?;

            if status.success() {
                Ok(())
            } else {
                Err(format!("{} command failed with status: {}", cmd, status))
            }
        }
        PrivilegeEscalation::None => {
            if args.is_empty() {
                return Err("No command specified".to_string());
            }
            let cmd = args[0];
            let cmd_args: Vec<&str> = args[1..].to_vec();

            let status = Command::new(cmd)
                .args(&cmd_args)
                .status()
                .map_err(|e| format!("Failed to execute {}: {}", cmd, e))?;

            if status.success() {
                Ok(())
            } else {
                Err(format!("Command failed with status: {}", status))
            }
        }
    }
}

#[allow(dead_code)]
pub fn is_root() -> bool {
    unsafe { libc::getuid() == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_privilege_escalation_command() {
        assert_eq!(PrivilegeEscalation::Sudo.command(), Some("sudo"));
        assert_eq!(PrivilegeEscalation::Doas.command(), Some("doas"));
        assert_eq!(PrivilegeEscalation::None.command(), None);
    }

    #[test]
    fn test_privilege_escalation_as_str() {
        assert_eq!(PrivilegeEscalation::Sudo.as_str(), "sudo");
        assert_eq!(PrivilegeEscalation::Doas.as_str(), "doas");
        assert_eq!(PrivilegeEscalation::None.as_str(), "none");
    }

    #[test]
    fn test_privilege_escalation_equality() {
        assert_eq!(PrivilegeEscalation::Sudo, PrivilegeEscalation::Sudo);
        assert_ne!(PrivilegeEscalation::Sudo, PrivilegeEscalation::Doas);
        assert_ne!(PrivilegeEscalation::Sudo, PrivilegeEscalation::None);
    }

    #[test]
    fn test_detect() {
        let result = detect();
        assert!(
            result == PrivilegeEscalation::Sudo
                || result == PrivilegeEscalation::Doas
                || result == PrivilegeEscalation::None
        );
    }

    #[test]
    fn test_is_root() {
        let result = is_root();
        if result {
            assert_eq!(unsafe { libc::getuid() }, 0);
        } else {
            assert_ne!(unsafe { libc::getuid() }, 0);
        }
    }

    #[test]
    fn test_save_and_load_preference() {
        let temp_dir = std::env::temp_dir();
        let config_path = temp_dir.join("lpm_test_privilege.conf");

        save_preference(&config_path, PrivilegeEscalation::Sudo);
        let loaded = load_preference(&config_path);
        assert_eq!(loaded, PrivilegeEscalation::Sudo);

        save_preference(&config_path, PrivilegeEscalation::Doas);
        let loaded = load_preference(&config_path);
        assert_eq!(loaded, PrivilegeEscalation::Doas);

        let _ = std::fs::remove_file(&config_path);
    }

    #[test]
    fn test_load_preference_nonexistent() {
        let temp_dir = std::env::temp_dir();
        let config_path = temp_dir.join("lpm_test_nonexistent.conf");
        let _ = std::fs::remove_file(&config_path);

        let result = load_preference(&config_path);
        assert!(
            result == PrivilegeEscalation::Sudo
                || result == PrivilegeEscalation::Doas
                || result == PrivilegeEscalation::None
        );
    }
}
