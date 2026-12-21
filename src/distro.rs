//! Linux distribution detection and quick package-management commands.

use crate::template::shell_quote_word;
use std::env;
use std::fs;

/// Supported package manager families.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageManager {
    Apt,
    Dnf,
    Pacman,
}

impl PackageManager {
    /// Human-readable package manager name.
    pub fn name(self) -> &'static str {
        match self {
            PackageManager::Apt => "apt",
            PackageManager::Dnf => "dnf",
            PackageManager::Pacman => "pacman",
        }
    }

    /// Command that installs the given packages.
    pub fn install_command(self, packages: &[String]) -> Result<String, String> {
        if packages.is_empty() {
            return Err("com i requires at least one package name".to_string());
        }
        let list = quote_packages(packages);
        Ok(match self {
            PackageManager::Apt => format!("sudo apt install -y {list}"),
            PackageManager::Dnf => format!("sudo dnf install -y {list}"),
            PackageManager::Pacman => format!("sudo pacman -S {list}"),
        })
    }

    /// Command that removes the given packages, or performs automatic cleanup
    /// when no package is given (where the package manager supports it).
    pub fn remove_command(self, packages: &[String]) -> Result<String, String> {
        if packages.is_empty() {
            return match self {
                PackageManager::Apt => Ok("sudo apt autoremove -y".to_string()),
                PackageManager::Dnf => Ok("sudo dnf autoremove -y".to_string()),
                PackageManager::Pacman => Err(
                    "com r requires at least one package name on pacman-based systems".to_string(),
                ),
            };
        }
        let list = quote_packages(packages);
        Ok(match self {
            PackageManager::Apt => format!("sudo apt remove -y {list}"),
            PackageManager::Dnf => format!("sudo dnf remove -y {list}"),
            PackageManager::Pacman => format!("sudo pacman -Rns {list}"),
        })
    }

    /// Command that updates the whole system.
    pub fn update_command(self) -> String {
        match self {
            PackageManager::Apt => "sudo apt update && sudo apt upgrade -y".to_string(),
            PackageManager::Dnf => "sudo dnf upgrade -y".to_string(),
            PackageManager::Pacman => "sudo pacman -Syu".to_string(),
        }
    }
}

fn quote_packages(packages: &[String]) -> String {
    packages
        .iter()
        .map(|p| shell_quote_word(p))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parsed fields of `/etc/os-release`.
#[derive(Debug, Clone, Default)]
pub struct OsRelease {
    pub id: String,
    pub id_like: Vec<String>,
    pub pretty_name: Option<String>,
}

/// Parse `/etc/os-release` content.
pub fn parse_os_release(content: &str) -> OsRelease {
    let mut release = OsRelease::default();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim().trim_matches('"').trim_matches('\'');
        match key {
            "ID" => release.id = value.to_ascii_lowercase(),
            "ID_LIKE" => {
                release.id_like = value
                    .split_whitespace()
                    .map(|v| v.to_ascii_lowercase())
                    .collect();
            }
            "PRETTY_NAME" => release.pretty_name = Some(value.to_string()),
            _ => {}
        }
    }
    release
}

fn manager_for_token(token: &str) -> Option<PackageManager> {
    match token {
        "fedora" | "rhel" | "centos" | "rocky" | "almalinux" | "ol" | "nobara" | "bazzite" => {
            Some(PackageManager::Dnf)
        }
        "debian" | "ubuntu" | "linuxmint" | "mint" | "pop" | "elementary" | "kali" | "raspbian" => {
            Some(PackageManager::Apt)
        }
        "arch" | "manjaro" | "endeavouros" | "garuda" | "cachyos" => Some(PackageManager::Pacman),
        _ => None,
    }
}

/// Detect the package manager from the parsed os-release data.
pub fn package_manager_from_release(release: &OsRelease) -> Option<PackageManager> {
    if let Some(manager) = manager_for_token(&release.id) {
        return Some(manager);
    }
    release
        .id_like
        .iter()
        .find_map(|token| manager_for_token(token))
}

/// Detect the package manager for the running system.
///
/// `COM_OS_RELEASE` can point to an alternative file, which is useful for
/// testing and for inspecting containers or images.
pub fn detect_package_manager() -> Result<(PackageManager, OsRelease), String> {
    let path = env::var("COM_OS_RELEASE")
        .ok()
        .filter(|p| !p.trim().is_empty())
        .unwrap_or_else(|| "/etc/os-release".to_string());
    let content = fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let release = parse_os_release(&content);
    match package_manager_from_release(&release) {
        Some(manager) => Ok((manager, release)),
        None => {
            let id = if release.id.is_empty() {
                "unknown".to_string()
            } else {
                release.id.clone()
            };
            Err(format!(
                "unsupported or unrecognized distribution (ID={id}); quick commands support apt, dnf and pacman families"
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_os_release_fields() {
        let release = parse_os_release(
            "NAME=\"Fedora Linux\"\nID=fedora\nID_LIKE=\"rhel centos\"\nPRETTY_NAME=\"Fedora Linux 41\"\n",
        );
        assert_eq!(release.id, "fedora");
        assert_eq!(release.id_like, vec!["rhel", "centos"]);
        assert_eq!(release.pretty_name.as_deref(), Some("Fedora Linux 41"));
    }

    #[test]
    fn detects_families_from_id_and_id_like() {
        let cases = [
            ("ID=fedora\n", PackageManager::Dnf),
            (
                "ID=rocky\nID_LIKE=\"rhel centos fedora\"\n",
                PackageManager::Dnf,
            ),
            ("ID=ubuntu\nID_LIKE=debian\n", PackageManager::Apt),
            (
                "ID=linuxmint\nID_LIKE=\"ubuntu debian\"\n",
                PackageManager::Apt,
            ),
            ("ID=manjaro\nID_LIKE=arch\n", PackageManager::Pacman),
            ("ID=endeavouros\nID_LIKE=arch\n", PackageManager::Pacman),
        ];
        for (content, expected) in cases {
            let release = parse_os_release(content);
            assert_eq!(
                package_manager_from_release(&release),
                Some(expected),
                "{content}"
            );
        }
    }

    #[test]
    fn unknown_distro_is_none() {
        let release = parse_os_release("ID=plan9\n");
        assert_eq!(package_manager_from_release(&release), None);
    }

    #[test]
    fn quick_commands_match_plan() {
        let pkgs = vec!["htop".to_string()];
        assert_eq!(
            PackageManager::Apt.install_command(&pkgs).unwrap(),
            "sudo apt install -y htop"
        );
        assert_eq!(
            PackageManager::Dnf.install_command(&pkgs).unwrap(),
            "sudo dnf install -y htop"
        );
        assert_eq!(
            PackageManager::Pacman.install_command(&pkgs).unwrap(),
            "sudo pacman -S htop"
        );
        assert_eq!(
            PackageManager::Apt.remove_command(&[]).unwrap(),
            "sudo apt autoremove -y"
        );
        assert_eq!(
            PackageManager::Apt.update_command(),
            "sudo apt update && sudo apt upgrade -y"
        );
        assert_eq!(PackageManager::Pacman.update_command(), "sudo pacman -Syu");
    }

    #[test]
    fn package_names_are_shell_quoted() {
        let pkgs = vec!["foo; rm -rf /".to_string()];
        assert_eq!(
            PackageManager::Apt.install_command(&pkgs).unwrap(),
            "sudo apt install -y 'foo; rm -rf /'"
        );
    }
}
