//! First-run bootstrap: install the binary into `/usr/local/bin/com` and
//! persist the Bash integration in `~/.bashrc`.

use crate::state;
use std::env;
use std::fs;
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Default installation target for the binary.
pub const INSTALL_TARGET: &str = "/usr/local/bin/com";

/// Line appended to `~/.bashrc` to load the shell integration.
pub const BASHRC_LINE: &str = r#"eval "$(com init bash)""#;

/// Marker comment added before the integration line.
pub const BASHRC_MARKER: &str = "# COM shell integration";

/// Result of the first-run bootstrap check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// No installation was needed (already installed, non-interactive or disabled).
    Skipped,
    /// The binary was installed/updated and/or the shell integration was restored.
    Installed {
        target: PathBuf,
        bashrc_updated: bool,
        binary_updated: bool,
    },
}

/// Run the bootstrap when executing the release binary.
///
/// The bootstrap keeps the installed copy and `~/.bashrc` in sync:
/// - installs or updates `/usr/local/bin/com` when it is missing or differs
///   from the running executable,
/// - appends `eval "$(com init bash)"` to `~/.bashrc` when it is missing.
///
/// It is skipped when everything is already in sync, in non-interactive
/// contexts (unless `COM_FORCE_INSTALL=1` is set for testing), or when
/// `COM_NO_AUTO_INSTALL=1` is set.
pub fn bootstrap() -> Result<Outcome, String> {
    if env::var("COM_NO_AUTO_INSTALL").ok().as_deref() == Some("1") {
        return Ok(Outcome::Skipped);
    }

    let current =
        env::current_exe().map_err(|e| format!("cannot determine current executable path: {e}"))?;
    let current = fs::canonicalize(&current).unwrap_or(current);

    let target = env::var("COM_INSTALL_PATH")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(INSTALL_TARGET));
    let target = fs::canonicalize(&target).unwrap_or(target);

    let home = home_dir()?;

    let binary_in_sync = current == target || target_is_same_file(&current, &target);
    let bashrc_in_sync = has_bashrc_integration(&home)?;

    if binary_in_sync && bashrc_in_sync {
        return Ok(Outcome::Skipped);
    }

    let forced = env::var("COM_FORCE_INSTALL").ok().as_deref() == Some("1");
    let interactive = io::stdin().is_terminal() && io::stderr().is_terminal();
    if !interactive && !forced {
        return Ok(Outcome::Skipped);
    }

    let mut bashrc_updated = false;
    let mut binary_updated = false;

    if !binary_in_sync {
        let sudo = env::var("COM_SUDO")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "sudo".to_string());
        install_binary(&current, &target, &sudo)?;
        binary_updated = true;
    }

    if !bashrc_in_sync {
        bashrc_updated = ensure_bashrc_integration(&home)?;
    }

    let mut current_state = state::load_state();
    current_state.installed = true;
    state::save_state(&current_state)?;

    Ok(Outcome::Installed {
        target,
        bashrc_updated,
        binary_updated,
    })
}

/// Return true when `target` exists and has identical contents to `current`.
fn target_is_same_file(current: &Path, target: &Path) -> bool {
    match (fs::read(current), fs::read(target)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Return the user's home directory from `HOME`.
pub fn home_dir() -> Result<PathBuf, String> {
    let home = env::var("HOME").map_err(|_| "HOME is not set".to_string())?;
    let home = home.trim();
    if home.is_empty() {
        return Err("HOME is empty".to_string());
    }
    Ok(PathBuf::from(home))
}

/// Copy the current executable to `target` with mode 0755 using `sudo`.
pub fn install_binary(current: &Path, target: &Path, sudo: &str) -> Result<(), String> {
    let status = Command::new(sudo)
        .arg("install")
        .arg("-m")
        .arg("0755")
        .arg(current)
        .arg(target)
        .status()
        .map_err(|e| format!("cannot run '{sudo}' to install {}: {e}", target.display()))?;

    if !status.success() {
        return Err(format!(
            "installation to {} failed (command exited with {status}); ~/.bashrc was not modified",
            target.display()
        ));
    }

    if !target.is_file() {
        return Err(format!(
            "installation reported success but {} is missing",
            target.display()
        ));
    }

    Ok(())
}

fn read_bashrc(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Ok(content) => Ok(content),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(err) => Err(format!("cannot read {}: {err}", path.display())),
    }
}

/// Return true when `~/.bashrc` already contains the integration line.
pub fn has_bashrc_integration(home: &Path) -> Result<bool, String> {
    let content = read_bashrc(&home.join(".bashrc"))?;
    Ok(content.lines().any(|line| line.trim() == BASHRC_LINE))
}

/// Ensure `~/.bashrc` contains `eval "$(com init bash)"`.
///
/// Returns `Ok(true)` when the file was modified, `Ok(false)` when the line
/// was already present.
pub fn ensure_bashrc_integration(home: &Path) -> Result<bool, String> {
    let path = home.join(".bashrc");
    let content = read_bashrc(&path)?;

    if content.lines().any(|line| line.trim() == BASHRC_LINE) {
        return Ok(false);
    }

    let mut updated = content;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    if !updated.is_empty() && !updated.ends_with("\n\n") {
        updated.push('\n');
    }
    if !updated.contains(BASHRC_MARKER) {
        updated.push_str(BASHRC_MARKER);
        updated.push('\n');
    }
    updated.push_str(BASHRC_LINE);
    updated.push('\n');

    fs::write(&path, updated).map_err(|err| format!("cannot write {}: {err}", path.display()))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = env::temp_dir().join(format!(
            "com-install-test-{label}-{}-{nanos}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn creates_bashrc_when_missing() {
        let home = temp_dir("missing");
        let changed = ensure_bashrc_integration(&home).unwrap();
        assert!(changed);
        let content = fs::read_to_string(home.join(".bashrc")).unwrap();
        assert!(content.contains(BASHRC_MARKER));
        assert!(content.contains(BASHRC_LINE));

        // Second call must be idempotent.
        let changed_again = ensure_bashrc_integration(&home).unwrap();
        assert!(!changed_again);
        let content_again = fs::read_to_string(home.join(".bashrc")).unwrap();
        assert_eq!(
            content_again.matches(BASHRC_LINE).count(),
            1,
            "{content_again}"
        );
        fs::remove_dir_all(&home).ok();
    }

    #[test]
    fn appends_to_existing_bashrc_without_newline() {
        let home = temp_dir("existing");
        fs::write(home.join(".bashrc"), "export FOO=bar").unwrap();
        let changed = ensure_bashrc_integration(&home).unwrap();
        assert!(changed);
        let content = fs::read_to_string(home.join(".bashrc")).unwrap();
        assert!(content.starts_with("export FOO=bar\n"));
        assert!(content.lines().any(|line| line.trim() == BASHRC_LINE));
        fs::remove_dir_all(&home).ok();
    }

    #[test]
    fn does_not_duplicate_existing_line() {
        let home = temp_dir("dup");
        let original = format!("export FOO=bar\n{BASHRC_LINE}\n");
        fs::write(home.join(".bashrc"), &original).unwrap();
        let changed = ensure_bashrc_integration(&home).unwrap();
        assert!(!changed);
        let content = fs::read_to_string(home.join(".bashrc")).unwrap();
        assert_eq!(content, original);
        fs::remove_dir_all(&home).ok();
    }

    #[cfg(unix)]
    #[test]
    fn install_binary_uses_sudo_arguments() {
        use std::os::unix::fs::PermissionsExt;

        let dir = temp_dir("sudo");
        let source = dir.join("source-com");
        let target = dir.join("bin").join("com");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&source, b"fake-binary").unwrap();

        // Fake sudo that runs the requested command directly and logs args.
        let fake_sudo = dir.join("fake-sudo");
        let log = dir.join("sudo.log");
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" > '{}'\nexec \"$@\"\n",
            log.display()
        );
        fs::write(&fake_sudo, script).unwrap();
        fs::set_permissions(&fake_sudo, fs::Permissions::from_mode(0o755)).unwrap();

        install_binary(&source, &target, fake_sudo.to_str().unwrap()).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"fake-binary");
        let mode = fs::metadata(&target).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755);
        let logged = fs::read_to_string(&log).unwrap();
        assert!(logged.contains("install -m 0755"));
        assert!(logged.contains(&source.display().to_string()));
        assert!(logged.contains(&target.display().to_string()));

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn failed_sudo_returns_error() {
        let dir = temp_dir("fail");
        let source = dir.join("source-com");
        let target = dir.join("com");
        fs::write(&source, b"fake-binary").unwrap();
        let fake_sudo = dir.join("fake-sudo-fail");
        fs::write(&fake_sudo, "#!/bin/sh\nexit 1\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&fake_sudo, fs::Permissions::from_mode(0o755)).unwrap();
        }

        let err = install_binary(&source, &target, fake_sudo.to_str().unwrap()).unwrap_err();
        assert!(err.contains("failed"));
        assert!(!target.exists());
        fs::remove_dir_all(&dir).ok();
    }
}
