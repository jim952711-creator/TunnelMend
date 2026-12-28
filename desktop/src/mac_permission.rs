//! Optional per-user permission. The signed helper is installed once through
//! macOS authorization. The login password never passes through this app.
use super::{client, config, service_error, service_script};
use crate::profile::Profile;
use std::{
    fs,
    io::{Read, Write},
    net::Shutdown,
    os::unix::{
        fs::{FileTypeExt, MetadataExt},
        net::UnixStream,
    },
    path::Path,
    process::Command,
    sync::OnceLock,
    time::Duration,
};

const BASE: &str = "/Library/PrivilegedHelperTools/local.tunnelmend.desktop.control";
const SOCKET: &str = "/private/var/run/local.tunnelmend.desktop.control.sock";
const BROKEN: &str = "授权组件未响应，请在连接配置中重新授权或撤销";
const PREPARE: &str = "无法准备授权组件，请检查 Homebrew 和命令行工具";
const CONTROL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vpn-control"));
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Permission {
    #[default]
    Off,
    Allowed,
    Repair,
}

fn uid() -> u32 {
    // SAFETY: getuid has no preconditions.
    unsafe { libc::getuid() }
}

fn code_hash() -> Option<&'static str> {
    static HASH: OnceLock<Option<String>> = OnceLock::new();
    HASH.get_or_init(|| {
        let arch = if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x86_64"
        };
        let result = Command::new("/usr/bin/codesign")
            .args(["-dvvv", "--arch", arch])
            .arg(std::env::current_exe().ok()?)
            .output()
            .ok()?;
        if !result.status.success() {
            return None;
        }
        String::from_utf8(result.stderr)
            .ok()?
            .lines()
            .find_map(|s| s.strip_prefix("CDHash="))
            .filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_owned)
    })
    .as_deref()
}

pub fn permission() -> Permission {
    let owner = Path::new(BASE).join("owner");
    let Ok(meta) = owner.symlink_metadata() else {
        return Permission::Off;
    };
    if meta.uid() != 0 || meta.mode() & 0o022 != 0 || !meta.is_file() {
        return Permission::Repair;
    }
    if let Some(hash) = code_hash()
        && fs::read_to_string(owner).is_ok_and(|v| v.trim() == format!("{} {hash}", uid()))
        && fs::symlink_metadata(SOCKET)
            .is_ok_and(|m| m.file_type().is_socket() && m.uid() == uid() && m.mode() & 0o077 == 0)
    {
        Permission::Allowed
    } else {
        Permission::Repair
    }
}

fn prepare(folder: &Path, client: &str) -> Result<String, String> {
    fs::write(folder.join("control"), CONTROL).map_err(|_| PREPARE)?;
    // Only this fixed service entry point accepts an already validated profile
    // over stdin. It never opens files chosen by the caller or stops legacy jobs.
    fs::write(folder.join("service.sh"), service_script()).map_err(|_| PREPARE)?;
    let result = Command::new("/bin/sh")
        .args(["-c", include_str!("mac-prepare.sh"), "tunnelmend"])
        .arg(folder)
        .arg(client)
        .output()
        .map_err(|_| PREPARE)?;
    if !result.status.success() {
        return Err(PREPARE.into());
    }
    let sums = Command::new("/usr/bin/shasum")
        .current_dir(folder)
        .args([
            "-a",
            "256",
            "control",
            "service.sh",
            "openfortivpn",
            "ssl.dylib",
            "crypto.dylib",
        ])
        .output()
        .map_err(|_| PREPARE)?;
    if !sums.status.success() {
        return Err(PREPARE.into());
    }
    Ok(String::from_utf8_lossy(&sums.stdout).trim().to_owned())
}

pub fn authorize(enable: bool) -> Result<(), String> {
    let mut cmd = Command::new("/usr/bin/osascript");
    cmd.args(["-e",r#"on run argv
set cmd to "/usr/bin/env -i PATH=/usr/bin:/bin:/usr/sbin:/sbin /bin/sh -c " & quoted form of (item 1 of argv) & " tunnelmend"
repeat with i from 3 to count of argv
    set cmd to cmd & " " & quoted form of (item i of argv)
end repeat
with timeout of 240 seconds
    do shell script cmd with administrator privileges with prompt (item 2 of argv)
end timeout
end run"#,include_str!("mac-permission.sh")]);
    let folder;
    if enable {
        let client = client().ok_or("请先安装 openfortivpn")?;
        let hash = code_hash().ok_or("请使用 DMG 中已签名的 TunnelMend")?;
        folder = tempfile::tempdir().map_err(|_| PREPARE)?;
        let sums = prepare(folder.path(), client)?;
        cmd.args(["允许本机当前用户通过此版本 TunnelMend 连接和断开公司 VPN？将安装按需启动的「TunnelMend Helper」，可在连接配置中撤销。","grant",&uid().to_string(),hash]).arg(folder.path()).arg(sums);
    } else {
        cmd.args(["撤销 TunnelMend 的始终允许权限，并移除授权组件？", "revoke"]);
    }
    let result = cmd.output().map_err(|_| "无法请求管理员权限")?;
    if !result.status.success() {
        return Err(service_error(&String::from_utf8_lossy(&result.stderr)));
    }
    if enable {
        for _ in 0..20 {
            if permission() == Permission::Allowed {
                return request(b'?', None);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        return Err(BROKEN.into());
    }
    if permission() != Permission::Off {
        return Err("未能确认授权已撤销".into());
    }
    Ok(())
}

fn send(action: u8, profile: Option<&Profile>) -> std::io::Result<String> {
    let mut socket = UnixStream::connect(SOCKET)?;
    socket.set_read_timeout(Some(Duration::from_secs(35)))?;
    socket.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut hello = [0; 3];
    socket.read_exact(&mut hello)?;
    if hello != *b"OK\n" {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    socket.write_all(&[action])?;
    if let Some(p) = profile {
        writeln!(
            socket,
            "host = {}\nport = {}\nusername = {}\npassword = {}\ntrusted-cert = {}",
            p.host, p.port, p.user, p.password, p.cert
        )?;
    }
    socket.shutdown(Shutdown::Write)?;
    let mut reply = String::new();
    socket.take(4096).read_to_string(&mut reply)?;
    Ok(reply)
}

fn request(action: u8, profile: Option<&Profile>) -> Result<(), String> {
    let reply = send(action, profile).map_err(|_| BROKEN)?;
    if action == b'?' || reply.lines().any(|l| l == "TUNNELMEND_OK") {
        Ok(())
    } else if reply.is_empty() {
        Err(BROKEN.into())
    } else {
        Err(service_error(&reply))
    }
}

pub fn switch(start: bool) -> Result<(), String> {
    if !start {
        return request(b'S', None);
    }
    let p = Profile::load(&config())?;
    p.validate()?;
    request(b'N', Some(&p))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_relocates_dependencies_and_checks_the_fingerprint() {
        let Some(bin) = client() else { return };
        let temp = tempfile::tempdir().unwrap();
        let hash = prepare(temp.path(), bin).unwrap();
        assert_eq!(hash.lines().count(), 5);
        let service = fs::read_to_string(temp.path().join("service.sh")).unwrap();
        assert!(service.contains(&format!("{BASE}/openfortivpn")));
        assert!(service.contains(r#"[ "$3" != "-" ] || fail LEGACY_RUNNING"#));
        assert!(service.contains("trusted-cert"));
        assert!(!service.contains("__WORKER__"));
        assert!(
            Command::new("/bin/sh")
                .arg("-n")
                .arg(temp.path().join("service.sh"))
                .status()
                .unwrap()
                .success()
        );
    }
}
