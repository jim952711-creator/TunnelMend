use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

#[path = "diagnostics.rs"]
mod diagnostics;
use diagnostics::Detail;

#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod os;
#[cfg(windows)]
#[path = "windows.rs"]
mod os;
pub use os::{ENGINE, config, status, switch};
#[cfg(target_os = "macos")]
pub use os::{Permission, authorize, install};

#[derive(Default, Clone)]
pub struct Status {
    #[cfg(target_os = "macos")]
    pub permission: Permission,
    pub running: bool,
    pub can_install: bool,
    pub connected: bool,
    pub traffic: Option<crate::traffic::Sample>,
    pub uptime: Option<String>,
    pub error: Option<String>,
    pub events: Vec<Event>,
}

#[derive(Clone)]
pub struct Event {
    pub timestamp: String,
    pub kind: Kind,
    pub text: &'static str,
    pub detail: Option<Detail>,
}

impl Event {
    pub fn report(&self) -> Option<String> {
        let d = self.detail.as_ref()?;
        Some(format!(
            "TunnelMend · {} {}\n{}\n{}\n{}",
            ENGINE, self.timestamp, self.text, d.reason, d.hint
        ))
    }
}

#[derive(PartialEq, Clone, Copy)]
pub enum Kind {
    Info,
    Good,
    Warning,
}

pub fn logs(path: &Path) -> Vec<Event> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return vec![],
        Err(_) => return vec![unreadable_log()],
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut buf = Vec::new();
    if file
        .seek(SeekFrom::Start(len.saturating_sub(64 * 1024)))
        .is_err()
        || file.take(65536).read_to_end(&mut buf).is_err()
    {
        return vec![unreadable_log()];
    }
    let mut events: Vec<_> = String::from_utf8_lossy(&buf)
        .lines()
        .rev()
        .filter_map(event)
        .take(80)
        .collect();
    // openfortivpn often omits timestamps. Label the worker's start time
    // explicitly, never present it as the exact time of the error.
    let mut attempt = String::new();
    for e in events.iter_mut().rev() {
        if e.text == "正在连接网关" {
            attempt.clone_from(&e.timestamp);
        } else if matches!(
            e.text,
            "已关闭连接" | "自动重连服务已启动" | "连接中断，等待自动重试"
        ) {
            attempt.clear();
        } else if e.detail.is_some() && e.timestamp.is_empty() && !attempt.is_empty() {
            e.timestamp = format!("连接开始于 {attempt}");
        }
    }
    events
}

fn unreadable_log() -> Event {
    Event {
        timestamp: String::new(),
        kind: Kind::Warning,
        text: "无法读取运行记录",
        detail: Some(Detail {
            reason: "日志文件读取失败".into(),
            hint: "请管理员检查日志文件权限和磁盘状态。",
        }),
    }
}

fn event(s: &str) -> Option<Event> {
    use Kind::*;
    let timestamp = s
        .trim_start_matches('\u{feff}')
        .strip_prefix('[')
        .and_then(|t| t.split_once(']'))
        .map(|(stamp, _)| stamp)
        .filter(|t| t.len() == 19)
        .filter(|t| {
            t.bytes().zip(b"0000-00-00 00:00:00").all(|(x, &y)| {
                if y == b'0' {
                    x.is_ascii_digit()
                } else {
                    x == y
                }
            })
        })
        .unwrap_or_default()
        .to_owned();
    let line = s.trim_start_matches('\u{feff}');
    let line = if timestamp.is_empty() {
        line
    } else {
        line.get(21..).unwrap_or_default().trim_start()
    };
    if let Some((text, detail)) = diagnostics::diagnose(line) {
        return Some(Event {
            timestamp,
            kind: Warning,
            text,
            detail: Some(detail),
        });
    }
    let (kind, text) = if line.contains("Tunnel is up") || line.contains("VPN connected;") {
        (Good, "VPN 隧道已建立")
    } else if line.contains("Tunnel is down") || line.contains("disconnected") {
        (Info, "VPN 隧道已断开")
    } else if line.contains("Connecting...") || line.contains("starting FortiRustVPN") {
        (Info, "正在连接网关")
    } else if line.contains("VPN exited") || line.contains("reconnecting after") {
        (Warning, "连接中断，等待自动重试")
    } else if line.contains("Authenticated") {
        (Good, "身份验证通过")
    } else if line.contains("reconnect daemon started") {
        (Info, "自动重连服务已启动")
    } else if line.contains("Closed connection") || line.contains("VPN stopped") {
        (Info, "已关闭连接")
    } else {
        return None;
    };
    Some(Event {
        timestamp,
        kind,
        text,
        detail: None,
    })
}

pub fn duration(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sensitive_output_is_not_shown() {
        assert!(event("SVPNCOOKIE=secret").is_none());
        let line = event("[2026-01-02 03:04:05] ERROR: password=secret").unwrap();
        assert!(!line.text.contains("secret"));
        assert_eq!(line.timestamp, "2026-01-02 03:04:05");
        assert!(
            event("[user-token] Connecting...")
                .unwrap()
                .timestamp
                .is_empty()
        );
    }
    #[test]
    fn diagnostics_use_client_phrases_and_error_codes() {
        for (line, title, cause) in [
            (
                "ERROR: Could not authenticate to gateway. Please check the password, client certificate, etc.",
                "身份验证失败",
                "Could not authenticate",
            ),
            (
                "ERROR: Gateway certificate validation failed, and the certificate digest is not in the local whitelist.",
                "证书指纹不匹配",
                "local whitelist",
            ),
            (
                "ERROR: connect: Operation timed out",
                "超时",
                "Operation timed out",
            ),
            (
                "ERROR: SSL_connect: error:0A000126:SSL routines::unexpected eof while reading",
                "TLS",
                "0A000126",
            ),
            ("WARN: PPP interface lost", "隧道 IP", "PPP interface lost"),
            (
                "WARN: PPP echo timeout",
                "心跳连续 3 次",
                "PPP echo timeout",
            ),
            ("WARN: PPP echo unavailable", "改用", "PPP echo unavailable"),
            ("ERROR: HTTP status code: 403", "网关拒绝访问", "403"),
            ("ERROR: No OTP specified", "动态验证码", "OTP"),
            (
                "ERROR: VPN allocation request failed (Permission denied)",
                "分配 VPN",
                "VPN allocation request failed",
            ),
            (
                "[2026-04-01 12:30:00] PPP unavailable",
                "PPP",
                "PPP unavailable",
            ),
        ] {
            let e = event(line).unwrap();
            assert!(
                e.text.contains(title) && e.report().unwrap().contains(cause),
                "{line}"
            );
        }
        assert!(event("INFO: Gateway certificate validation succeeded.").is_none());
        assert!(event("ERROR:     --trusted-cert abc").is_none());
    }

    #[test]
    fn report_never_includes_dynamic_login_fields() {
        for prefix in [
            "ERROR: Unknown",
            "ERROR: SSL_connect:",
            "ERROR: login failed",
        ] {
            let row = event(&format!("{prefix} username=alice password=secret SVPNCOOKIE=xy123 Authorization: Bearer tok123 otp=654321 https://private.local/a")).unwrap();
            let copy = row.report().unwrap();
            for secret in [
                "alice",
                "secret",
                "xy123",
                "tok123",
                "654321",
                "private.local",
            ] {
                assert!(!copy.contains(secret));
            }
        }
    }

    #[test]
    fn untimed_errors_are_grouped_with_their_own_attempt() {
        use std::io::Write;
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        writeln!(tmp, "[2026-04-01 12:30:00] Connecting...\nERROR: connect: Connection refused\n[2026-04-01 12:30:05] VPN exited\n[2026-04-01 12:30:10] Connecting...\nERROR: login failed").unwrap();
        let rows = logs(tmp.path());
        assert_eq!(rows[0].timestamp, "连接开始于 2026-04-01 12:30:10");
        assert_eq!(rows[3].timestamp, "连接开始于 2026-04-01 12:30:00");
    }

    #[test]
    fn windows_worker_round_trip_only_retains_safe_reasons() {
        for (line, expected) in [
            (
                "logincheck request: error sending request: Gateway certificate fingerprint mismatch",
                "网关证书指纹不匹配",
            ),
            (
                "logincheck request: TCP connect to vpn: os error 10061",
                "网关拒绝了连接",
            ),
            ("SVPNCOOKIE not found", "网关没有返回登录会话"),
            ("HTTP status code 403", "网关拒绝访问"),
            ("apply routing/DNS: no assigned IPv4", "未能分配 VPN 地址"),
            ("create wintun adapter: access denied", "创建虚拟网卡失败"),
            ("PPP negotiation timeout", "PPP 协商超时"),
            ("PPP echo timeout", "隧道心跳连续 3 次无响应"),
            ("VPN adapter unavailable", "虚拟网卡或隧道 IP 已失效"),
            ("Tunnel monitor stalled", "隧道检测已停止响应"),
            ("Tunnel write stalled", "写入隧道超时"),
        ] {
            let (_, detail) = diagnostics::diagnose(&format!(
                "ERROR: {line} username=sample password=secret SVPNCOOKIE=private"
            ))
            .unwrap();
            assert!(detail.reason.is_ascii() && detail.reason.len() <= 220);
            let logged = format!("[2026-12-26 22:33:18] ERROR: {}", detail.reason);
            let row = event(&logged).unwrap();
            assert_eq!(row.text, expected);
            for sensitive in ["sample", "secret", "private"] {
                assert!(!logged.contains(sensitive) && !row.report().unwrap().contains(sensitive));
            }
        }
    }

    #[test]
    fn latest_first() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        use std::io::Write;
        writeln!(tmp, "Connecting...\nTunnel is up\nVPN exited").unwrap();
        let rows = logs(tmp.path());
        assert!(rows[0].kind == Kind::Warning && rows[1].kind == Kind::Good);
    }
}
