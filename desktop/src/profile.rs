use std::{fs, io::Write, path::Path};
use toml_edit::{DocumentMut, value};

#[derive(Clone, Default, PartialEq)]
pub struct Profile {
    pub host: String,
    pub port: String,
    pub user: String,
    pub password: String,
    pub keychain: bool,
    pub cert: String,
}

const KEYCHAIN_MARKER: &str = "# password-store = macos-keychain-v1";

type Result<T> = std::result::Result<T, String>;

impl Profile {
    pub fn blank() -> Self {
        Self {
            port: "443".into(),
            ..Self::default()
        }
    }

    fn local(raw: &str) -> Result<Self> {
        if raw.trim().is_empty() {
            return Ok(Self::blank());
        }
        Self::parse(raw, cfg!(windows))
    }

    pub fn validate(&self) -> Result<()> {
        if self.host.is_empty()
            || self.host.len() > 253
            || !self
                .host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
            || self.host.split('.').any(|part| {
                part.is_empty() || part.len() > 63 || part.starts_with('-') || part.ends_with('-')
            })
        {
            return Err("请输入网关域名或 IPv4 地址，不含协议和端口".into());
        }
        if !matches!(self.port.parse::<u16>(), Ok(1..)) {
            return Err("端口应为 1 到 65535 之间的整数".into());
        }
        if self.user.is_empty()
            || (self.password.is_empty() && !(cfg!(target_os = "macos") && self.keychain))
            || self.password == "YOUR_PASSWORD_HERE"
        {
            return Err("请填写用户名和密码".into());
        }
        for s in [&self.user, &self.password] {
            if s.chars().any(char::is_control) || s.trim() != s {
                return Err("用户名和密码不能包含控制字符或首尾空格".into());
            }
        }
        if self.cert.len() != 64 || !self.cert.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("证书指纹应为 64 位 SHA-256 十六进制字符串".into());
        }
        Ok(())
    }

    pub fn address(&self) -> String {
        if self.host.is_empty() {
            "尚未配置".to_owned()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    pub fn load(path: &Path) -> Result<Self> {
        let raw = read(path)?;
        Self::local(&raw)
    }

    fn parse(raw: &str, windows: bool) -> Result<Self> {
        let mut p = Self {
            port: "443".into(),
            ..Self::default()
        };
        if windows {
            let doc = toml(raw)?;
            let field = |key: &str| {
                doc.get(key)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_owned()
            };
            p.host = field("host");
            p.cert = field("trusted_cert");
            p.user = field("username");
            p.password = field("password");
            if p.password == "YOUR_PASSWORD_HERE" {
                p.password.clear();
            }
            if let Some(port) = doc.get("port").and_then(|v| v.as_integer()) {
                p.port = port.to_string();
            }
        } else {
            p.keychain = raw.lines().any(|line| line.trim() == KEYCHAIN_MARKER);
            let mut seen = std::collections::HashSet::new();
            for line in raw.lines() {
                let Some((key, v)) = line.split_once('=') else {
                    continue;
                };
                let key = key.trim();
                let field = match key {
                    "host" => &mut p.host,
                    "port" => &mut p.port,
                    "username" => &mut p.user,
                    "password" => &mut p.password,
                    "trusted-cert" => &mut p.cert,
                    _ => continue,
                };
                if !seen.insert(key) {
                    return Err(format!("配置包含多个 {key}，请在原文件中编辑"));
                }
                *field = v.trim().to_owned();
            }
            if p.keychain && seen.contains("password") {
                return Err("配置同时包含钥匙串标记和密码，请检查配置文件".into());
            }
        }
        Ok(p)
    }

    fn render(&self, raw: &str, windows: bool) -> Result<String> {
        self.validate()?;
        if windows {
            let mut doc = toml(raw)?;
            doc["host"] = value(&self.host);
            doc["port"] = value(self.port.parse::<i64>().map_err(|_| "端口无效")?);
            doc["username"] = value(&self.user);
            doc["password"] = value(&self.password);
            doc["trusted_cert"] = value(&self.cert);
            doc["insecure"] = value(false);
            return Ok(doc.to_string());
        }
        let mut out = String::new();
        for line in raw.lines() {
            if line.trim() == KEYCHAIN_MARKER {
                continue;
            }
            if !matches!(
                line.split_once('=').map(|(k, _)| k.trim()),
                Some("host" | "port" | "username" | "password" | "trusted-cert")
            ) {
                out.push_str(line);
                out.push('\n');
            }
        }
        for (k, v) in [
            ("host", &self.host),
            ("port", &self.port),
            ("username", &self.user),
            ("password", &self.password),
            ("trusted-cert", &self.cert),
        ] {
            if !v.is_empty() {
                out.push_str(&format!("{k} = {v}\n"));
            }
        }
        if self.keychain {
            out.push_str(KEYCHAIN_MARKER);
            out.push('\n');
        }
        Ok(out)
    }

    #[cfg(target_os = "macos")]
    pub fn for_connection(mut self, lookup: impl FnOnce(&Self) -> Result<String>) -> Result<Self> {
        self.validate()?;
        if self.keychain {
            self.password = lookup(&self)?;
            self.keychain = false;
            self.validate()?;
        }
        Ok(self)
    }

    #[cfg(target_os = "macos")]
    pub fn write_session(&self, out: &mut impl Write) -> std::io::Result<()> {
        writeln!(
            out,
            "host = {}\nport = {}\nusername = {}\npassword = {}\ntrusted-cert = {}",
            self.host, self.port, self.user, self.password, self.cert
        )
    }

    pub fn save(&self, path: &Path, original: &Self) -> Result<()> {
        self.save_with(
            path,
            original,
            #[cfg(target_os = "macos")]
            crate::keychain::store,
        )
    }

    fn save_with(
        &self,
        path: &Path,
        original: &Self,
        #[cfg(target_os = "macos")] store: impl FnOnce(&Self) -> Result<()>,
    ) -> Result<()> {
        let raw = read(path)?;
        if Self::local(&raw)? != *original {
            return Err("配置已被其他程序修改，请重新载入后再保存".into());
        }
        #[cfg(windows)]
        let data = self.render(&raw, true)?;
        #[cfg(target_os = "macos")]
        let data = {
            self.validate()?;
            if self.password.is_empty() {
                if self == original && original.keychain {
                    return Ok(());
                }
                return Err("账号或网关已更改，请重新输入 VPN 密码".into());
            }
            let mut metadata = self.clone();
            metadata.keychain = true;
            metadata.password.clear();
            metadata.render(&raw, false)?
        };
        let dir = path.parent().ok_or("配置路径无效")?;
        fs::create_dir_all(dir).map_err(|_| "无法创建配置目录")?;
        let mut tmp =
            tempfile::NamedTempFile::new_in(dir).map_err(|_| "无法写入配置目录，请检查权限")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            tmp.as_file()
                .set_permissions(fs::Permissions::from_mode(0o600))
                .map_err(|_| "无法限制配置文件权限")?;
        }
        #[cfg(windows)]
        {
            use std::{os::windows::process::CommandExt, process::Command};
            let status = Command::new(r"C:\Windows\System32\icacls.exe")
                .arg(tmp.path())
                .args([
                    "/inheritance:r",
                    "/grant:r",
                    "*S-1-5-18:(F)",
                    "*S-1-5-32-544:(F)",
                ])
                .creation_flags(0x08000000)
                .status();
            if !status.is_ok_and(|s| s.success()) {
                return Err("无法限制配置访问权限，已取消保存".into());
            }
        }
        tmp.write_all(data.as_bytes())
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|_| "配置写入失败")?;
        #[cfg(target_os = "macos")]
        store(self)?;
        tmp.persist(path).map_err(|_| {
            if cfg!(target_os = "macos") {
                "密码已存入钥匙串，但未能替换配置文件，请检查权限"
            } else {
                "无法替换配置文件，请检查权限"
            }
        })?;
        Ok(())
    }
}

fn read(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(s.trim_start_matches('\u{feff}').to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(_) => Err("无法读取配置，请检查文件权限和 UTF-8 编码".into()),
    }
}

fn toml(raw: &str) -> Result<DocumentMut> {
    raw.parse()
        .map_err(|_| "config.toml 格式错误，已保留原文件".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn save(p: &Profile, path: &Path, original: &Profile) -> Result<()> {
        p.save_with(
            path,
            original,
            #[cfg(target_os = "macos")]
            |_| Ok(()),
        )
    }

    fn example() -> Profile {
        Profile {
            host: "vpn.example.org".into(),
            port: "10443".into(),
            user: "用户名".into(),
            password: r#"a=b"c\d"#.into(),
            keychain: false,
            cert: "a".repeat(64),
        }
    }
    #[test]
    fn examples_are_parseable_but_cannot_connect() {
        for (windows, raw) in [
            (false, include_str!("../../examples/macos.conf.example")),
            (true, include_str!("../../examples/windows.toml.example")),
        ] {
            let profile = Profile::parse(raw, windows).unwrap();
            assert_eq!(profile.host, "vpn.example.org");
            assert_eq!(profile.cert, "0".repeat(64));
            assert!(profile.validate().is_err());
        }
    }

    #[test]
    fn formats_round_trip() {
        for (win, other) in [(true, "keepalive_secs = 60"), (false, "set-dns = 0")] {
            let p = example();
            let a = p.render(other, win).unwrap();
            let b = p.render(&a, win).unwrap();
            assert!(b.contains(other));
            assert_eq!(b.matches("password").count(), 1);
            assert!(Profile::parse(&b, win).unwrap() == p);
        }
    }
    #[test]
    fn new_install_has_no_endpoint_or_credentials() {
        let p = Profile::local("").unwrap();
        assert!(
            p.host.is_empty() && p.cert.is_empty() && p.user.is_empty() && p.password.is_empty()
        );
        assert!(p.validate().is_err());
    }

    #[test]
    fn saves_custom_gateway_and_requires_a_fingerprint() {
        let mut p = example();
        p.host = "other.example.org".into();
        let raw = p.render("insecure = true", true).unwrap();
        assert!(raw.contains("insecure = false"));
        assert!(Profile::parse(&raw, true).unwrap() == p);
        for invalid in ["", "bad", &"g".repeat(64)] {
            p.cert = invalid.to_string();
            assert!(p.validate().is_err());
        }
    }

    #[test]
    fn rejects_invalid_entries() {
        for s in ["0", "65536", "-1", ""] {
            let mut p = example();
            p.port = s.into();
            assert!(p.validate().is_err());
        }
        let mut p = example();
        p.password.push_str("\nset-dns=0");
        assert!(p.validate().is_err());
        assert!(Profile::parse("trusted-cert = a\ntrusted-cert = b", false).is_err());
        assert!(Profile::parse("password = 'malformed", true).is_err());
    }
    #[test]
    fn no_overwriting_newer_profile() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("test.conf");
        let blank = Profile::load(&file).unwrap();
        let saved = example();
        save(&saved, &file, &blank).unwrap();
        assert!(save(&saved, &file, &blank).is_err());
        let loaded = Profile::load(&file).unwrap();
        #[cfg(windows)]
        assert!(loaded == saved);
        #[cfg(target_os = "macos")]
        assert!(loaded.keychain && loaded.password.is_empty() && loaded.user == saved.user);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&file).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }
    #[cfg(target_os = "macos")]
    fn mac_sample() -> Profile {
        let mut p = Profile::blank();
        if p.host.is_empty() {
            p = example();
        }
        p.user = "sample".into();
        p.password = "old=demo".into();
        p
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn migration_failure_does_not_replace_password_and_retries_need_no_lookup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("desktop.conf");
        let p = mac_sample();
        let raw = p.render("set-dns = 0", false).unwrap();
        fs::write(&path, &raw).unwrap();
        let loaded = Profile::load(&path).unwrap();
        assert!(loaded == p);
        assert!(
            p.save_with(&path, &loaded, |_| Err("cancelled".into()))
                .is_err()
        );
        assert_eq!(read(&path).unwrap(), raw);
        let mut remembered = String::new();
        p.save_with(&path, &loaded, |q| {
            remembered.clone_from(&q.password);
            Ok(())
        })
        .unwrap();
        let clean = read(&path).unwrap();
        assert!(clean.contains(KEYCHAIN_MARKER) && clean.contains("set-dns = 0"));
        assert!(!clean.contains("old=demo") && !clean.contains("password ="));
        let mut saved = Profile::load(&path).unwrap();
        assert!(saved.keychain && saved.password.is_empty() && saved.validate().is_ok());
        saved
            .save_with(&path, &saved, |_| panic!("unchanged keychain item"))
            .unwrap();
        assert!(
            saved
                .clone()
                .for_connection(|_| Err("denied".into()))
                .is_err()
        );
        assert!(
            saved
                .clone()
                .for_connection(|_| Ok("bad\noption=x".into()))
                .is_err()
        );
        let mut calls = 0;
        let session = saved
            .clone()
            .for_connection(|q| {
                calls += 1;
                assert_eq!(q.user, p.user);
                Ok(remembered.clone())
            })
            .unwrap();
        for _ in 0..3 {
            let mut bytes = Vec::new();
            session.write_session(&mut bytes).unwrap();
            let data = String::from_utf8(bytes).unwrap();
            assert!(data.contains("password = old=demo\n") && !data.contains(KEYCHAIN_MARKER));
        }
        assert_eq!(calls, 1);
        let before = saved.clone();
        saved.user = "different".into();
        assert!(
            saved
                .save_with(&path, &before, |_| panic!("stale password"))
                .is_err()
        );
        saved = before.clone();
        saved.password = "new=demo".into();
        saved
            .save_with(&path, &before, |q| {
                remembered.clone_from(&q.password);
                Ok(())
            })
            .unwrap();
        assert_eq!(remembered, "new=demo");
        assert!(!read(&path).unwrap().contains("new=demo"));
    }
}
