use super::{Status, duration, logs};
use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};

pub const ENGINE: &str = "FortiRustVPN";
fn dir() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}
pub fn config() -> PathBuf {
    dir().join("data").join("desktop.toml")
}

fn control(action: &str) -> Result<String, String> {
    let out = Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("windows-control.ps1"),
        ])
        .env("TUNNELMEND_ACTION", action)
        .env("TUNNELMEND_HOME", dir())
        .creation_flags(0x08000000)
        .output()
        .map_err(|_| "无法启动 Windows PowerShell")?;
    if !out.status.success() {
        return Err(match out.status.code() {
            Some(2) => "后台服务未启动，请检查任务计划程序和运行记录",
            Some(3) => "其他 VPN 客户端仍在运行，请先停止旧版连接",
            Some(4) => "缺少 VPN 组件，请重新安装 TunnelMend",
            _ => "操作失败，请检查管理员权限及任务计划程序",
        }
        .into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

pub fn status() -> Result<Status, String> {
    let line = control("status")?;
    let fields: Vec<_> = line.split('|').collect();
    if !matches!(fields.len(), 3 | 6) {
        return Err("无法读取计划任务状态".into());
    }
    let log = dir().join("data/vpn.log");
    let connected = fields[0] == "True" && fields[1] == "True";
    let traffic = if connected && fields.len() == 6 {
        crate::traffic::Sample::read(fields[3].to_owned(), fields[4], fields[5])
    } else {
        None
    };
    Ok(Status {
        can_install: false,
        running: fields[0] == "True",
        connected,
        traffic,
        uptime: fields[2].parse().ok().map(duration),
        events: logs(&log),
        error: None,
    })
}

pub fn switch(start: bool) -> Result<(), String> {
    if start {
        crate::profile::Profile::load(&config())?.validate()?;
    }
    control(if start { "start" } else { "stop" }).map(|_| ())
}
