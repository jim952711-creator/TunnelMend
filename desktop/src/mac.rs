use super::{Status, duration, logs};
use crate::profile::Profile;
use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

#[path = "mac_permission.rs"]
mod permission;
pub use permission::{Permission, authorize};

pub const ENGINE: &str = "openfortivpn";
const LOG: &str = "/Library/Logs/tunnelmend-reconnect.log";
const DESKTOP_SERVICE: &str = "system/local.tunnelmend.desktop.reconnect";
const LEGACY_SERVICE: &str = "system/local.tunnelmend.cli.reconnect";
const CONNECTED: &str = "/private/var/run/local.tunnelmend.desktop.reconnect.connected";
const SESSION: &str = "/private/var/run/tunnelmend-desktop";

pub fn config() -> PathBuf {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let root = PathBuf::from(env::var_os("HOME").expect("home directory")).join(".config");
        config_path(&root)
    })
    .clone()
}

fn config_path(root: &Path) -> PathBuf {
    root.join("tunnelmend/desktop.conf")
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let result = Command::new(program).args(args).output().ok()?;
    result
        .status
        .success()
        .then(|| String::from_utf8_lossy(&result.stdout).trim().to_owned())
}

fn process_time(s: &str) -> Option<String> {
    let (days, time) = s.split_once('-').unwrap_or(("0", s));
    let mut seconds = days.parse::<u64>().ok()? * 86400;
    for (v, factor) in time.split(':').rev().zip([1, 60, 3600]) {
        seconds += v.parse::<u64>().ok()? * factor;
    }
    Some(duration(seconds))
}

fn pid_of(job: &str) -> Option<&str> {
    job.lines()
        .find_map(|line| line.trim().strip_prefix("pid = "))
        .filter(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

fn brew() -> Option<&'static str> {
    ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
        .into_iter()
        .find(|p| Path::new(p).is_file())
}

pub fn install() -> Result<(), String> {
    let brew = brew().ok_or("未找到 Homebrew，请联系管理员安装 openfortivpn")?;
    let result = Command::new(brew)
        .args(["install", "openfortivpn"])
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .env("HOMEBREW_NO_INSTALL_CLEANUP", "1")
        .stdin(std::process::Stdio::null())
        .status();
    if result.is_ok_and(|s| s.success()) && client().is_some() {
        Ok(())
    } else {
        Err("安装失败，请检查 Homebrew 权限和网络".into())
    }
}

fn client() -> Option<&'static str> {
    [
        "/opt/homebrew/bin/openfortivpn",
        "/usr/local/bin/openfortivpn",
    ]
    .into_iter()
    .find(|p| Path::new(p).is_file())
}

// Treat only launchctl's "service not found" as a stopped service.
// A failed status query must not be mistaken for a successful disconnect.
fn service(label: &str) -> Result<Option<String>, String> {
    let result = Command::new("/bin/launchctl")
        .args(["print", label])
        .output()
        .map_err(|_| "无法启动 launchctl 查询后台状态")?;
    match result.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&result.stdout).into_owned())),
        Some(113) => Ok(None),
        _ => Err("无法确认 VPN 后台状态，请刷新重试".into()),
    }
}

pub fn status() -> Result<Status, String> {
    let mut st = Status {
        events: logs(Path::new(LOG)),
        permission: permission::permission(),
        ..Default::default()
    };
    let job = match service(DESKTOP_SERVICE)? {
        None => service(LEGACY_SERVICE)?,
        loaded => loaded,
    };
    let Some(job) = job else {
        if client().is_none() && st.permission != Permission::Allowed {
            st.can_install = brew().is_some();
            st.error = Some(
                if st.can_install {
                    "点击安装将通过 Homebrew 安装 openfortivpn"
                } else {
                    "请联系管理员安装 Homebrew 和 openfortivpn"
                }
                .into(),
            );
        }
        return Ok(st);
    };
    st.running = true;
    let Some(pid) = pid_of(&job) else {
        return Ok(st);
    };
    let child = if job.contains(SESSION) && !job.contains("worker.sh") {
        pid.to_owned()
    } else {
        let Some(child) = output("/usr/bin/pgrep", &["-P", pid, "-x", "openfortivpn"]) else {
            return Ok(st);
        };
        child.lines().next().unwrap_or_default().to_owned()
    };
    st.uptime = output("/bin/ps", &["-o", "etime=", "-p", &child]).and_then(|s| process_time(&s));
    if output("/usr/bin/pgrep", &["-P", &child, "-x", "pppd"]).is_none() {
        return Ok(st);
    }
    let marker = std::fs::read_to_string(CONNECTED).unwrap_or_default();
    let mut fields = marker.split_whitespace();
    let iface = if job.contains(CONNECTED) {
        st.connected = fields.next() == Some(child.as_str());
        fields.next()
    } else {
        st.connected = output("/sbin/ifconfig", &["-lu"])
            .is_some_and(|s| s.split_whitespace().any(|i| i.starts_with("ppp")));
        None
    };
    if st.connected {
        st.traffic = output("/usr/sbin/netstat", &["-ibn"])
            .and_then(|table| ppp_sample(&table, &child, iface));
    }
    Ok(st)
}

// Only the link row has interface counters. Older workers published just
// the PID, so skip sampling if they cannot be matched unambiguously.
fn ppp_sample(table: &str, pid: &str, iface: Option<&str>) -> Option<crate::traffic::Sample> {
    let mut links = table
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .filter(|row| {
            row.len() >= 3
                && row[2].starts_with("<Link#")
                && row[0]
                    .strip_prefix("ppp")
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                && iface.is_none_or(|name| row[0] == name)
        });
    let row = links.next()?;
    if links.next().is_some() || row.len() < 10 {
        return None;
    }
    // Address may be blank. The last seven columns are Ipkts, Ierrs,
    // Ibytes, Opkts, Oerrs, Obytes, Coll.
    let tail = &row[row.len() - 7..];
    crate::traffic::Sample::read(format!("{pid}:{}:{}", row[0], row[2]), tail[2], tail[5])
}

#[test]
fn reads_only_the_selected_ppp_link() {
    let one = "en0 1500 <Link#4> aa:bb 50 0 100 22 0 70 0
ppp0 1354 <Link#23> 10 0 5000000000 9 42 120 0
ppp0 1354 10 10.0.0.1 10 - 5000000000 9 - 120 -";
    assert_eq!(
        ppp_sample(one, "23", None).unwrap().bytes,
        [5_000_000_000, 120]
    );
    assert!(ppp_sample(one, "23", Some("ppp7")).is_none());
    let two = format!("{one}\nppp7 1354 <Link#25> 1 0 2 3 0 4 0");
    assert!(ppp_sample(&two, "23", None).is_none());
    assert_eq!(ppp_sample(&two, "23", Some("ppp7")).unwrap().bytes, [2, 4]);
    assert!(ppp_sample("ppp7 1354 <Link#25> 1", "23", None).is_none());
}

fn service_script() -> String {
    include_str!("mac-service.sh").replace("__WORKER__", include_str!("mac-worker.sh"))
}

// Only a user-initiated start resolves the Keychain entry. The worker gets
// one validated session snapshot, also used for every unattended retry.
pub fn switch(start: bool) -> Result<(), String> {
    let profile = if start {
        Some(Profile::load(&config())?.for_connection(crate::keychain::read)?)
    } else {
        None
    };
    if permission::permission() == Permission::Allowed
        && (start || service(DESKTOP_SERVICE)?.is_some())
    {
        return permission::switch(profile.as_ref());
    }
    let mode = if !start { "stop" } else { "new" };
    let binary = client().unwrap_or("");
    if mode == "new" && binary.is_empty() {
        return Err("请先安装 openfortivpn".into());
    }
    // osascript takes filenames only. Drop the private handoff file on
    // success, cancellation or failure; the root service owns its own copy.
    let handoff = profile.as_ref().map(session_file).transpose()?;
    let source = handoff
        .as_ref()
        .map_or(Path::new("/dev/null"), |f| f.path());
    let service = service_script();
    let output=Command::new("/usr/bin/osascript")
        .args(["-e",r#"on run args
set cmd to "/bin/sh -c " & quoted form of (item 1 of args) & " tunnelmend " & quoted form of (item 2 of args) & " " & quoted form of (item 3 of args) & " " & quoted form of (item 4 of args)
do shell script cmd with administrator privileges
end run"#,&service,mode,binary]).arg(source)
        .output().map_err(|_|"无法请求管理员权限")?;
    if output.status.success() {
        Ok(())
    } else {
        Err(service_error(&String::from_utf8_lossy(&output.stderr)))
    }
}

fn session_file(p: &Profile) -> Result<tempfile::NamedTempFile, String> {
    const ERROR: &str = "无法准备 VPN 临时会话";
    let mut file = tempfile::NamedTempFile::new().map_err(|_| ERROR)?;
    p.write_session(&mut file).map_err(|_| ERROR)?;
    Ok(file)
}

fn service_error(message: &str) -> String {
    if let Some(code) = message
        .split_once("TUNNELMEND_BOOTSTRAP_")
        .and_then(|(_, rest)| rest.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|s| s.parse::<u8>().ok())
    {
        return format!("系统拒绝注册桌面版 VPN 服务（launchctl 错误 {code}）");
    }
    for (key, hint) in [
        ("-128", "已取消管理员授权"),
        ("TUNNELMEND_STOP_TIMEOUT", "后台仍未退出，请稍后刷新状态"),
        ("TUNNELMEND_BUSY", "另一个窗口正在操作 VPN，请稍候"),
        (
            "TUNNELMEND_LEGACY_RUNNING",
            "旧版服务正在运行，请刷新后先断开旧连接",
        ),
        (
            "TUNNELMEND_DISABLED",
            "桌面版 VPN 服务已被禁用，请联系系统管理员",
        ),
        ("TUNNELMEND_INVALID_PLIST", "后台服务配置格式无效"),
        (
            "TUNNELMEND_START_TIMEOUT",
            "已提交启动请求，暂未查到服务，请刷新状态",
        ),
        (
            "TUNNELMEND_HELPER",
            "无法安装或移除授权组件，请检查系统权限",
        ),
        ("TUNNELMEND_CLIENT", "未找到 openfortivpn 客户端"),
        ("TUNNELMEND_PROFILE", "无法加载 VPN 配置，请检查连接配置"),
        ("TUNNELMEND_DIRECTORY", "无法创建服务目录，请检查管理员权限"),
    ] {
        if message.contains(key) {
            return hint.into();
        }
    }
    "未能完成管理员操作，请检查系统授权或服务配置".into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leaves_legacy_config_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let scripts = dir.path().join("tunnelmend");
        std::fs::create_dir_all(&scripts).unwrap();
        std::fs::write(scripts.join("config"), "username = demo\n").unwrap();
        let selected = config_path(dir.path());
        assert_eq!(selected, dir.path().join("tunnelmend/desktop.conf"));
        assert!(
            crate::profile::Profile::load(&selected)
                .unwrap()
                .user
                .is_empty()
        );
    }

    #[test]
    fn session_accepts_only_valid_gateway_fields() {
        let script = service_script();
        let (_, filter) = script.split_once("    awk '").unwrap();
        let (filter, _) = filter.split_once("' \"$3\"").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("sample");
        let run = |sample: &str| {
            std::fs::write(&profile, sample).unwrap();
            Command::new("/usr/bin/awk")
                .arg(filter)
                .arg(&profile)
                .output()
                .unwrap()
        };
        let cert = "a".repeat(64);
        let valid = format!(
            "host = vpn.example.org\nport = 443\nusername = demo\npassword = test=a\ntrusted-cert = {cert}\n"
        );
        let output = run(&format!("{valid}set-dns = 0\n"));
        assert!(output.status.success());
        assert_eq!(String::from_utf8(output.stdout).unwrap(), valid);
        for invalid in [
            valid.replace("443", "65536"),
            valid.replace("vpn.example.org", "https://vpn.example.org"),
            format!("{valid}host = other\n"),
            valid.replace("test=a", ""),
            valid.replace(&cert, "bad"),
        ] {
            let rejected = run(&invalid);
            assert!(!rejected.status.success() && rejected.stdout.is_empty());
        }
    }

    #[test]
    fn desktop_has_independent_service_label() {
        let script = include_str!("mac-service.sh");
        assert_ne!(DESKTOP_SERVICE, LEGACY_SERVICE);
        for (key, service) in [("job", DESKTOP_SERVICE), ("legacy", LEGACY_SERVICE)] {
            let label = service.strip_prefix("system/").unwrap();
            assert!(script.lines().any(|line| line == format!("{key}={label}")));
        }
        assert!(!script.contains("launchctl enable "));
    }
    #[test]
    fn registration_errors_hide_raw_output() {
        let message = service_error("password=test TUNNELMEND_BOOTSTRAP_5 (1)");
        assert!(message.contains("错误 5") && !message.contains("password"));
        assert!(service_error("TUNNELMEND_DISABLED").contains("禁用"));
    }
    #[test]
    fn parse_macos_status() {
        assert_eq!(pid_of("job = {\n\tpid = 123\n}"), Some("123"));
        assert_eq!(process_time("01-02:04:06").unwrap(), "26:04:06");
        assert_eq!(process_time("02:09").unwrap(), "00:02:09");
    }
    #[test]
    fn temporary_handoff_is_private_and_removed_after_use() {
        use std::os::unix::fs::PermissionsExt;
        let p = Profile {
            user: "demo".into(),
            password: "demo=one".into(),
            ..Profile::blank()
        };
        let file = session_file(&p).unwrap();
        let path = file.path().to_owned();
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("password = demo=one\n")
        );
        drop(file);
        assert!(!path.exists());
    }
}
