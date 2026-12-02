//! Install/remove the system boot service for the CC-Switch daemon.
//!
//! The service runs as the invoking user's account, even when installation is
//! performed with sudo, so its database and live app configuration stay owned
//! by the same user as the interactive CLI.

use std::path::{Path, PathBuf};
use std::process::Command;

const SERVICE_NAME: &str = "cc-switch";
const SERVICE_MARKER: &str = "# Managed by cc-switch";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InitSystem {
    Systemd,
    OpenRc,
    Runit,
}

pub fn enable() -> Result<(), String> {
    require_root()?;
    let user = target_user()?;
    let home = user_home(&user)?;
    let executable = std::env::current_exe()
        .map_err(|error| format!("resolve cc-switch executable failed: {error}"))?;

    match detect_init_system()? {
        InitSystem::Systemd => install_systemd(&executable, &user, &home),
        InitSystem::OpenRc => install_openrc(&executable, &user, &home),
        InitSystem::Runit => install_runit(&executable, &user, &home),
    }
}

pub fn disable() -> Result<(), String> {
    require_root()?;
    match detect_init_system()? {
        InitSystem::Systemd => {
            let path = Path::new("/etc/systemd/system/cc-switch.service");
            ensure_managed_file(path)?;
            if !path.exists() {
                return Ok(());
            }
            run("systemctl", &["disable", "--now", "cc-switch.service"])?;
            remove_if_exists(path)?;
            run("systemctl", &["daemon-reload"])
        }
        InitSystem::OpenRc => {
            let path = Path::new("/etc/init.d/cc-switch");
            ensure_managed_file(path)?;
            if path.exists() {
                run("rc-service", &[SERVICE_NAME, "stop"])?;
            }
            let _ = run("rc-update", &["del", SERVICE_NAME, "default"]);
            remove_if_exists(path)
        }
        InitSystem::Runit => {
            let service_dir = Path::new("/etc/sv/cc-switch");
            let enabled = Path::new("/var/service/cc-switch");
            let enabled_service = runit_service_enabled(enabled, service_dir)?;
            let runit_dir_exists = runit_service_dir_exists(service_dir)?;
            let managed_run = if runit_dir_exists {
                runit_managed_run_file(service_dir)?
            } else {
                false
            };
            if enabled_service {
                if !managed_run {
                    return Err("enabled runit service has no CC-Switch-managed run script".into());
                }
                run("sv", &["down", "/var/service/cc-switch"])?;
                remove_if_exists(enabled)?;
            }
            remove_runit_service_definition(service_dir)
        }
    }
}

fn install_systemd(executable: &Path, user: &str, home: &Path) -> Result<(), String> {
    let unit = systemd_unit(executable, user, home, &service_environment()?)?;
    let path = Path::new("/etc/systemd/system/cc-switch.service");
    write_managed_file(path, &unit)?;
    run("systemctl", &["daemon-reload"])?;
    run("systemctl", &["enable", "--now", "cc-switch.service"])
}

fn systemd_unit(
    executable: &Path,
    user: &str,
    home: &Path,
    environment: &[(&'static str, String)],
) -> Result<String, String> {
    let executable = executable
        .to_str()
        .ok_or("executable path is not valid UTF-8")?;
    let home = home.to_str().ok_or("home path is not valid UTF-8")?;
    let unit = format!(
        r#"# Managed by cc-switch
[Unit]
Description=CC-Switch proxy supervisor
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User={}
Environment=HOME={}
ExecStart={} daemon start
{environment}
Restart=on-failure
RestartSec=3

[Install]
WantedBy=multi-user.target
"#,
        systemd_escape(user),
        systemd_escape(home),
        systemd_escape(executable),
        environment = environment
            .iter()
            .map(|(key, value)| format!("Environment={key}={}\n", systemd_escape(value)))
            .collect::<String>(),
    );
    Ok(unit)
}

fn install_openrc(executable: &Path, user: &str, home: &Path) -> Result<(), String> {
    let script = openrc_script(executable, user, home, &service_environment()?)?;
    let path = Path::new("/etc/init.d/cc-switch");
    write_managed_file(path, &script)?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|error| format!("set OpenRC service permissions failed: {error}"))?;
    run("rc-update", &["add", SERVICE_NAME, "default"])?;
    run("rc-service", &[SERVICE_NAME, "start"])
}

fn openrc_script(
    executable: &Path,
    user: &str,
    home: &Path,
    environment: &[(&'static str, String)],
) -> Result<String, String> {
    let executable = executable
        .to_str()
        .ok_or("executable path is not valid UTF-8")?;
    let home = home.to_str().ok_or("home path is not valid UTF-8")?;
    let mut script = format!(
        r#"#!/sbin/openrc-run
# Managed by cc-switch
name="CC-Switch proxy supervisor"
command='{}'
command_args='daemon start'
command_user='{}'
command_background=true
pidfile=/run/cc-switch.pid
export HOME='{}'
"#,
        shell_single_quote(executable),
        shell_single_quote(user),
        shell_single_quote(home),
    );
    for (key, value) in environment {
        script.push_str(&format!("export {key}='{}'\n", shell_single_quote(value)));
    }
    Ok(script)
}

fn install_runit(executable: &Path, user: &str, home: &Path) -> Result<(), String> {
    let service_dir = Path::new("/etc/sv/cc-switch");
    let enabled_path = Path::new("/var/service/cc-switch");
    let already_enabled = runit_service_enabled(enabled_path, service_dir)?;
    if runit_service_dir_exists(service_dir)? {
        if !runit_managed_run_file(service_dir)? {
            return Err(format!(
                "refusing to use existing runit service directory without a managed run script: {}",
                service_dir.display()
            ));
        }
    } else {
        std::fs::create_dir_all(service_dir)
            .map_err(|error| format!("create runit service directory failed: {error}"))?;
    }
    let run_script = runit_script(executable, user, home, &service_environment()?)?;
    let run_path = service_dir.join("run");
    write_managed_file(&run_path, &run_script)?;
    use std::os::unix::fs::{symlink, PermissionsExt};
    std::fs::set_permissions(&run_path, std::fs::Permissions::from_mode(0o755))
        .map_err(|error| format!("set runit service permissions failed: {error}"))?;
    if !already_enabled {
        symlink(service_dir, enabled_path)
            .map_err(|error| format!("enable runit service failed: {error}"))?;
    }
    run("sv", &["up", "/var/service/cc-switch"])
}

fn runit_script(
    executable: &Path,
    user: &str,
    home: &Path,
    environment: &[(&'static str, String)],
) -> Result<String, String> {
    let executable = executable
        .to_str()
        .ok_or("executable path is not valid UTF-8")?;
    let home = home.to_str().ok_or("home path is not valid UTF-8")?;
    let mut rendered_environment = format!("HOME='{}'", shell_single_quote(home));
    for (key, value) in environment {
        rendered_environment.push_str(&format!(" {key}='{}'", shell_single_quote(value)));
    }
    Ok(format!(
        "#!/bin/sh\n# Managed by cc-switch\nexec chpst -u '{}' env {} '{}' daemon start\n",
        shell_single_quote(user),
        rendered_environment,
        shell_single_quote(executable),
    ))
}

fn service_environment() -> Result<Vec<(&'static str, String)>, String> {
    [
        "CC_SWITCH_CONFIG_DIR",
        "CODEX_HOME",
        "CLAUDE_CONFIG_DIR",
        "XDG_CONFIG_HOME",
        "XDG_STATE_HOME",
    ]
    .into_iter()
    .filter_map(|key| std::env::var_os(key).map(|value| (key, value)))
    .map(|(key, value)| {
        let value = value
            .into_string()
            .map_err(|_| format!("{key} is not valid UTF-8"))?;
        if value.chars().any(char::is_control) {
            return Err(format!("{key} must not contain control characters"));
        }
        Ok((key, value))
    })
    .collect()
}

fn detect_init_system() -> Result<InitSystem, String> {
    if Path::new("/run/systemd/system").is_dir() {
        return Ok(InitSystem::Systemd);
    }
    if Path::new("/run/openrc").is_dir() {
        return Ok(InitSystem::OpenRc);
    }
    if Path::new("/run/runit/service").is_dir() || Path::new("/etc/runit/runsvdir/current").exists()
    {
        return Ok(InitSystem::Runit);
    }
    Err(
        "unsupported Linux init system: supported systems are systemd, OpenRC, and runit"
            .to_string(),
    )
}

fn target_user() -> Result<String, String> {
    if let Ok(user) = std::env::var("SUDO_USER") {
        if !user.is_empty() && user != "root" {
            return Ok(user);
        }
    }
    let output = Command::new("id")
        .arg("-un")
        .output()
        .map_err(|error| format!("resolve service user failed: {error}"))?;
    if !output.status.success() {
        return Err("resolve service user failed".to_string());
    }
    String::from_utf8(output.stdout)
        .map(|user| user.trim().to_string())
        .map_err(|error| format!("invalid service user: {error}"))
}

fn user_home(user: &str) -> Result<PathBuf, String> {
    let output = Command::new("getent")
        .args(["passwd", user])
        .output()
        .map_err(|error| format!("resolve home for {user} failed: {error}"))?;
    if !output.status.success() {
        return Err(format!("resolve home for {user} failed"));
    }
    let line = String::from_utf8_lossy(&output.stdout);
    line.split(':')
        .nth(5)
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| format!("no home directory found for {user}"))
}

fn require_root() -> Result<(), String> {
    // SAFETY: geteuid has no preconditions and does not access memory.
    if unsafe { libc::geteuid() } != 0 {
        return Err(
            "enabling or disabling the system boot service requires root; rerun with sudo".into(),
        );
    }
    Ok(())
}

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|error| format!("run {program} failed: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} {} exited with {status}", args.join(" ")))
    }
}

fn runit_service_dir_exists(service_dir: &Path) -> Result<bool, String> {
    match std::fs::symlink_metadata(service_dir) {
        Ok(metadata) if metadata.file_type().is_dir() => Ok(true),
        Ok(_) => Err(format!(
            "{} exists but is not a real directory",
            service_dir.display()
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!(
            "inspect runit service directory {} failed: {error}",
            service_dir.display()
        )),
    }
}

fn runit_managed_run_file(service_dir: &Path) -> Result<bool, String> {
    let run_path = service_dir.join("run");
    match std::fs::symlink_metadata(&run_path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(format!(
            "refusing to overwrite or remove runit service symlink {}",
            run_path.display()
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!(
            "inspect runit service file {} failed: {error}",
            run_path.display()
        )),
        Ok(_) => match std::fs::read_to_string(&run_path) {
            Ok(contents) if contents.contains(SERVICE_MARKER) => Ok(true),
            Ok(_) => Err(format!(
                "refusing to overwrite or remove unmanaged runit service file {}",
                run_path.display()
            )),
            Err(error) => Err(format!(
                "read runit service file {} failed: {error}",
                run_path.display()
            )),
        },
    }
}

fn remove_runit_service_definition(service_dir: &Path) -> Result<(), String> {
    if !runit_service_dir_exists(service_dir)? || !runit_managed_run_file(service_dir)? {
        return Ok(());
    }
    remove_if_exists(&service_dir.join("run"))?;
    match std::fs::remove_dir(service_dir) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::DirectoryNotEmpty => {
            log::warn!(
                "[daemon] kept non-empty runit service directory {} after removing the managed run script",
                service_dir.display()
            );
            Ok(())
        }
        Err(error) => Err(format!("remove runit service directory failed: {error}")),
    }
}

fn runit_service_enabled(link: &Path, service_dir: &Path) -> Result<bool, String> {
    match std::fs::symlink_metadata(link) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            let target = std::fs::read_link(link)
                .map_err(|error| format!("read runit service link failed: {error}"))?;
            if target == service_dir {
                Ok(true)
            } else {
                Err(format!("{} points to a different service", link.display()))
            }
        }
        Ok(_) => Err(format!(
            "{} exists and is not a service symlink",
            link.display()
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!(
            "inspect runit service link {} failed: {error}",
            link.display()
        )),
    }
}

fn write_managed_file(path: &Path, contents: &str) -> Result<(), String> {
    ensure_managed_file(path)?;
    std::fs::write(path, contents)
        .map_err(|error| format!("write service file {} failed: {error}", path.display()))
}

fn ensure_managed_file(path: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(format!(
            "refusing to overwrite or remove service symlink {}",
            path.display()
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "inspect service file {} failed: {error}",
            path.display()
        )),
        Ok(_) => match std::fs::read_to_string(path) {
            Ok(contents) if contents.contains(SERVICE_MARKER) => Ok(()),
            Ok(_) => Err(format!(
                "refusing to overwrite or remove unmanaged service file {}",
                path.display()
            )),
            Err(error) => Err(format!(
                "read service file {} failed: {error}",
                path.display()
            )),
        },
    }
}

fn remove_if_exists(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("remove {} failed: {error}", path.display())),
    }
}

fn systemd_escape(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%")
    )
}

fn shell_single_quote(value: &str) -> String {
    value.replace('\'', "'\\''")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systemd_escape_protects_quotes_and_specifiers() {
        assert_eq!(
            systemd_escape("/home/a b/100%/cc-switch"),
            "\"/home/a b/100%%/cc-switch\""
        );
        assert_eq!(systemd_escape("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }

    #[test]
    fn generated_service_files_run_as_target_user_and_start_at_boot() {
        let systemd = systemd_unit(
            Path::new("/opt/cc switch"),
            "appuser",
            Path::new("/home/appuser"),
            &[("CC_SWITCH_CONFIG_DIR", "/srv/cc switch/.cc-switch".into())],
        )
        .expect("render systemd unit");
        assert!(systemd.contains("User=\"appuser\""));
        assert!(systemd.contains("WantedBy=multi-user.target"));
        assert!(systemd.contains("ExecStart=\"/opt/cc switch\" daemon start"));
        let environment_line = "Environment=CC_SWITCH_CONFIG_DIR=\"/srv/cc switch/.cc-switch\"";
        assert!(systemd.contains(environment_line));
        assert!(systemd.find(environment_line).unwrap() < systemd.find("[Install]").unwrap());

        let openrc = openrc_script(
            Path::new("/opt/cc-switch"),
            "appuser",
            Path::new("/home/appuser"),
            &[("CODEX_HOME", "/srv/codex".into())],
        )
        .expect("render OpenRC service");
        assert!(openrc.contains("command_user='appuser'"));
        assert!(openrc.contains("command_background=true"));
        assert!(openrc.contains("export CODEX_HOME='/srv/codex'"));

        let runit = runit_script(
            Path::new("/opt/cc-switch"),
            "appuser",
            Path::new("/home/appuser"),
            &[("XDG_CONFIG_HOME", "/srv/user config".into())],
        )
        .expect("render runit service");
        assert!(runit.contains(
            "chpst -u 'appuser' env HOME='/home/appuser' XDG_CONFIG_HOME='/srv/user config'"
        ));
    }

    #[test]
    fn systemd_unit_passes_local_unit_verification_when_available() {
        if Command::new("systemd-analyze")
            .arg("--version")
            .output()
            .is_err()
        {
            return;
        }
        let executable = std::env::current_exe().expect("resolve test executable");
        let user_output = Command::new("id")
            .arg("-un")
            .output()
            .expect("resolve test user");
        let user = String::from_utf8(user_output.stdout)
            .expect("test username is UTF-8")
            .trim()
            .to_string();
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let unit = systemd_unit(&executable, &user, &home, &[]).expect("render service unit");
        let temp = tempfile::tempdir().expect("create temp directory");
        let path = temp.path().join("cc-switch.service");
        std::fs::write(&path, unit).expect("write generated unit to temp directory");

        let result = Command::new("systemd-analyze")
            .arg("verify")
            .arg(&path)
            .output()
            .expect("run systemd unit verifier");
        assert!(
            result.status.success(),
            "systemd unit verification failed: {}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
    }

    #[cfg(unix)]
    #[test]
    fn runit_service_link_must_be_owned_before_enable_or_disable_actions() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().expect("create temp directory");
        let service_dir = temp.path().join("sv/cc-switch");
        let foreign_service = temp.path().join("sv/other");
        let link = temp.path().join("service/cc-switch");
        std::fs::create_dir_all(&service_dir).expect("create service directory");
        std::fs::create_dir_all(&foreign_service).expect("create foreign service");
        std::fs::create_dir_all(link.parent().expect("link parent")).expect("create link parent");
        symlink(&foreign_service, &link).expect("create foreign service link");

        assert!(runit_service_enabled(&link, &service_dir)
            .expect_err("foreign service link must be rejected")
            .contains("different service"));
        assert_eq!(
            std::fs::read_link(&link).expect("read unchanged link"),
            foreign_service
        );
    }

    #[cfg(unix)]
    #[test]
    fn runit_service_directory_must_not_be_a_symlink() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().expect("create temp directory");
        let target = temp.path().join("target");
        let service_dir = temp.path().join("cc-switch");
        std::fs::create_dir(&target).expect("create target directory");
        symlink(&target, &service_dir).expect("create service directory symlink");

        assert!(runit_service_dir_exists(&service_dir)
            .expect_err("symlink directory should be rejected")
            .contains("not a real directory"));
    }

    #[test]
    fn runit_cleanup_removes_only_the_managed_run_script() {
        let temp = tempfile::tempdir().expect("create temp directory");
        let service_dir = temp.path().join("sv/cc-switch");
        std::fs::create_dir_all(&service_dir).expect("create runit service directory");
        let run_path = service_dir.join("run");
        let admin_file = service_dir.join("admin-data");
        std::fs::write(
            &run_path,
            format!("{SERVICE_MARKER}\nexec cc-switch daemon start\n"),
        )
        .expect("write managed service script");
        std::fs::write(&admin_file, "keep me").expect("write unrelated service data");

        assert!(runit_managed_run_file(&service_dir).expect("recognize managed run script"));
        remove_runit_service_definition(&service_dir).expect("remove managed service definition");
        assert!(!run_path.exists());
        assert_eq!(
            std::fs::read_to_string(&admin_file).expect("read admin data"),
            "keep me"
        );
        assert!(
            service_dir.is_dir(),
            "non-empty service directory is preserved"
        );
    }

    #[test]
    fn service_files_are_only_overwritten_when_owned_by_cc_switch() {
        let temp = tempfile::tempdir().expect("create temp directory");
        let path = temp.path().join("service");
        std::fs::write(&path, "# another service\n").expect("write foreign service");
        let original = std::fs::read(&path).expect("read foreign service");
        assert!(write_managed_file(&path, "new content")
            .expect_err("foreign service must not be overwritten")
            .contains("unmanaged service file"));
        assert_eq!(
            std::fs::read(&path).expect("read unchanged service"),
            original
        );

        std::fs::write(&path, format!("{SERVICE_MARKER}\n")).expect("mark owned service");
        assert!(write_managed_file(&path, &format!("{SERVICE_MARKER}\nupdated")).is_ok());
        assert!(ensure_managed_file(&temp.path().join("missing.service")).is_ok());
    }

    #[test]
    fn shell_quote_escapes_single_quotes() {
        assert_eq!(
            shell_single_quote("/home/o'connor/bin"),
            "/home/o'\\''connor/bin"
        );
    }
}
