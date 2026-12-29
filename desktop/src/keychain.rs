//! Keep credentials in the signed-in user's keychain. The privileged service
//! never looks up passwords and the settings form only sees a saved flag.
use crate::profile::Profile;
use security_framework::passwords::{PasswordOptions, generic_password, set_generic_password};

fn service(p: &Profile) -> String {
    format!(
        "{} VPN {}:{} {}",
        env!("CARGO_PKG_NAME"),
        p.host,
        p.port,
        p.cert.to_ascii_lowercase()
    )
}

pub fn store(p: &Profile) -> Result<(), String> {
    set_generic_password(&service(p), &p.user, p.password.as_bytes())
        .map_err(|_| "未能保存到钥匙串，请解锁登录钥匙串并允许访问".into())
}

pub fn read(p: &Profile) -> Result<String, String> {
    let query = PasswordOptions::new_generic_password(&service(p), &p.user);
    let bytes = generic_password(query).map_err(|e| {
        match e.code() {
            -25300 => "钥匙串中没有此账号的密码，请在连接配置中重新输入并保存",
            -128 => "已取消钥匙串访问，未发起连接",
            _ => "无法读取 VPN 密码，请解锁登录钥匙串并允许访问",
        }
        .to_owned()
    })?;
    String::from_utf8(bytes).map_err(|_| "钥匙串密码格式无效，请重新保存".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_is_bound_to_gateway_port_and_certificate() {
        let mut p = Profile::blank();
        let service0 = service(&p);
        p.host.push_str("other");
        assert_ne!(service0, service(&p));
        p = Profile::blank();
        p.port = "1234".into();
        assert_ne!(service0, service(&p));
        p = Profile::blank();
        p.cert = "a".repeat(64);
        assert_ne!(service0, service(&p));
    }

    // Opt-in only. The random, temporary account is the only entry this touches.
    #[test]
    #[ignore = "requires an unlocked macOS login keychain"]
    fn native_round_trip() {
        let _no_ui =
            security_framework::os::macos::keychain::SecKeychain::disable_user_interaction()
                .unwrap();
        let unique = tempfile::tempdir().unwrap();
        let mut p = Profile::blank();
        p.user = format!(
            "test-{}",
            unique.path().file_name().unwrap().to_string_lossy()
        );
        p.host = "test.invalid".into();
        p.cert = "0".repeat(64);
        p.password = "test=一".into();
        store(&p).unwrap();
        let first = read(&p);
        p.password = "test=二".into();
        let updated = store(&p);
        let second = read(&p);
        security_framework::passwords::delete_generic_password(&service(&p), &p.user).unwrap();
        assert_eq!(first.unwrap(), "test=一");
        updated.unwrap();
        assert_eq!(second.unwrap(), "test=二");
        assert!(read(&p).is_err());
    }
}
