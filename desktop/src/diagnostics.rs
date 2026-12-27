//! Match client diagnostics, never copy arbitrary log fields or server text.
//! The only variable values displayed are tightly scoped protocol error codes.
#[derive(Clone)]
pub struct Detail {
    pub reason: String,
    pub hint: &'static str,
}

type Rule = (&'static str, &'static str, &'static str);

// Specific failures precede the more general stage messages. The first
// column is also the safe excerpt shown in the log and on the clipboard.
const RULES: &[Rule] = &[
    (
        "VPN adapter unavailable",
        "虚拟网卡或隧道 IP 已失效",
        "将自动重连。若频繁出现，请检查 Wintun 驱动和其他 VPN。",
    ),
    (
        "VPN adapter stalled",
        "虚拟网卡收包超时",
        "将自动重连。若频繁出现，请检查虚拟网卡驱动。",
    ),
    (
        "PPP echo timeout",
        "隧道心跳连续 3 次无响应",
        "将自动重连。若频繁出现，请检查网络稳定性和网关会话。",
    ),
    (
        "PPP peer terminated tunnel",
        "网关已终止隧道",
        "将自动重连。若频繁出现，请管理员检查会话策略。",
    ),
    (
        "Tunnel write stalled",
        "写入隧道超时",
        "将自动重连。请检查网络是否中断。",
    ),
    (
        "Tunnel monitor stalled",
        "隧道检测已停止响应",
        "后台将重新启动连接进程。若问题持续，请检查网卡驱动。",
    ),
    (
        "VPN startup stalled",
        "连接启动超时",
        "后台将重新尝试连接。请检查网络或驱动是否可用。",
    ),
    (
        "TCP keepalive setup failed",
        "无法启用隧道保活",
        "请检查系统网络设置和安全软件策略。",
    ),
    (
        "Gateway certificate fingerprint mismatch",
        "网关证书指纹不匹配",
        "已阻止连接。请管理员核对网关证书和配置中的指纹。",
    ),
    (
        "Gateway configuration mismatch",
        "网关配置不匹配",
        "请停止重连，重新打开 TunnelMend 并保存登录配置。",
    ),
    (
        "TLS verification required",
        "旧配置禁用了证书校验",
        "请停止重连，重新保存配置以启用证书校验。",
    ),
    (
        "os error 10061",
        "网关拒绝了连接",
        "请管理员核对端口是否开放及 VPN 服务是否正常。",
    ),
    (
        "os error 10060",
        "连接超时",
        "可切换网络重试，并请管理员检查网关访问策略。",
    ),
    (
        "os error 10054",
        "连接被对端重置",
        "请检查网络稳定性及网关断开记录。",
    ),
    (
        "os error 10051",
        "网络不可达",
        "请检查本地网络连接和系统路由。",
    ),
    (
        "os error 10065",
        "无法访问网关",
        "请检查代理、路由和网络连接。",
    ),
    (
        "os error 10013",
        "系统拒绝了网络访问",
        "请检查防火墙和设备管理策略。",
    ),
    (
        "os error 11001",
        "无法解析主机地址",
        "请检查 DNS 和代理配置。",
    ),
    (
        "unsupported authentication challenge",
        "网关要求额外身份验证",
        "请联系管理员确认动态验证或单点登录要求。",
    ),
    (
        "OTP may be required",
        "网关可能需要动态验证码",
        "请确认账号的二次验证方式。",
    ),
    (
        "SVPNCOOKIE not found",
        "网关没有返回登录会话",
        "请核对账号、密码和 VPN 权限，并确认是否需要二次验证。",
    ),
    (
        "empty SVPNCOOKIE",
        "登录会话为空",
        "请核对登录信息及网关认证要求。",
    ),
    (
        "PPP negotiation timeout",
        "PPP 协商超时",
        "请管理员核查网关隧道模式和 PPP 设置。",
    ),
    (
        "tunnel closed during PPP negotiation",
        "PPP 协商时隧道被关闭",
        "请检查网关的隧道权限与断开记录。",
    ),
    (
        "tunnel closed",
        "VPN 隧道连接已关闭",
        "将自动重连。若频繁出现，请管理员检查网关日志。",
    ),
    (
        "no assigned IPv4",
        "未能分配 VPN 地址",
        "请管理员检查地址池和隧道权限。",
    ),
    (
        "load wintun from",
        "虚拟网卡驱动加载失败",
        "请检查安装目录中的 wintun.dll，必要时重新安装。",
    ),
    (
        "create wintun adapter",
        "创建虚拟网卡失败",
        "请检查管理员权限和 Wintun 驱动。",
    ),
    (
        "start wintun session",
        "启动虚拟网卡会话失败",
        "请关闭其他使用该网卡的 VPN 再重试。",
    ),
    (
        "restore system config failed",
        "恢复系统网络配置失败",
        "请检查 DNS 和路由设置，必要时联系管理员。",
    ),
    (
        "apply routing/DNS",
        "配置 VPN 路由或 DNS 失败",
        "请检查虚拟网卡和系统网络设置。",
    ),
    (
        "Administrator privileges required",
        "缺少管理员权限",
        "请以管理员身份重新启动 TunnelMend。",
    ),
    (
        "parse config TOML",
        "配置文件格式有误",
        "请停止重连，重新保存登录配置。",
    ),
    (
        "TLS handshake",
        "TLS 握手未完成",
        "请管理员检查证书和网关 TLS 服务。",
    ),
    (
        "TCP connect to",
        "无法连接 VPN 网关",
        "请检查网络及网关端口是否可达。",
    ),
    (
        "logincheck request",
        "无法完成登录请求",
        "请检查网络和网关服务，确认登录方式是否受支持。",
    ),
    (
        "client launch failed",
        "无法启动 VPN 客户端",
        "请检查安装文件是否完整及设备执行策略。",
    ),
    (
        "schedule registration failed",
        "无法启动 VPN 计划任务",
        "请检查管理员权限及 Windows 任务计划程序服务。",
    ),
    (
        "Could not authenticate to gateway. Please check the password, client certificate, etc.",
        "网关身份验证失败",
        "请核对用户名和密码，并确认是否需要客户端证书或二次验证。",
    ),
    (
        "Gateway certificate validation failed, and the certificate digest is not in the local whitelist",
        "网关证书指纹不匹配",
        "请管理员确认网关是否更换了证书，并核对配置中的指纹。",
    ),
    (
        "No route to host",
        "没有到网关的可用路由",
        "请检查网络连接和路由，或切换网络重试。",
    ),
    (
        "Operation now in progress",
        "连接尚未完成",
        "请检查网络稳定性，确认网关可以访问。",
    ),
    (
        "Nodename nor servname provided",
        "无法解析主机名或服务名",
        "请检查 DNS 及代理配置。",
    ),
    (
        "Name or service not known",
        "无法解析主机名或服务名",
        "请检查 DNS 及代理配置。",
    ),
    (
        "Temporary failure in name resolution",
        "地址解析暂时失败",
        "请检查 DNS 后再连接。",
    ),
    (
        "Connection aborted",
        "网络连接异常中止",
        "请检查网络是否切换，或使用热点重试。",
    ),
    ("Network is down", "网络已断开", "请恢复网络连接后重试。"),
    (
        "Can't assign requested address",
        "无法分配本地网络地址",
        "请检查当前网络接口和代理设置。",
    ),
    (
        "certificate revoked",
        "证书已被吊销",
        "请联系管理员核对证书状态。",
    ),
    (
        "No permission",
        "缺少访问权限",
        "请联系管理员确认账号权限和设备策略。",
    ),
    (
        "Too many open files",
        "系统打开的文件过多",
        "请关闭不需要的应用后再连接。",
    ),
    (
        "Library not loaded",
        "客户端依赖库加载失败",
        "请管理员检查 openfortivpn 是否安装完整。",
    ),
    (
        "Failed to create socket",
        "无法创建网络连接",
        "请检查网络设置和系统权限。",
    ),
    (
        "Could not restore default route",
        "恢复默认路由失败",
        "请确认本机网络和其他 VPN 的路由设置。",
    ),
    (
        "Bad HTTP response code",
        "网关返回异常 HTTP 状态",
        "请管理员检查网关响应和访问策略。",
    ),
    (
        "Could not read out an attribute value",
        "无法解析网关配置",
        "请管理员检查网关返回的配置格式。",
    ),
    (
        "The link was terminated because the peer is not responding",
        "PPP 对端无响应",
        "请切换网络重试，并确认网关会话状态。",
    ),
    (
        "We failed to authenticate ourselves to the peer",
        "PPP 身份验证失败",
        "请管理员确认隧道认证方式和账号权限。",
    ),
    (
        "LCP: timeout sending Config-Requests",
        "PPP 协商超时",
        "请检查网络状态，并请管理员检查 PPP 配置。",
    ),
    (
        "certificate digest is not in the local whitelist",
        "网关证书指纹不匹配",
        "请管理员核对网关证书与配置中的指纹，确认是否已换证。",
    ),
    (
        "certificate has expired",
        "证书已过期",
        "请核对系统日期和时间，并联系管理员检查证书有效期。",
    ),
    (
        "certificate is not yet valid",
        "证书尚未生效",
        "请核对系统日期和时间，并联系管理员检查证书有效期。",
    ),
    (
        "Unable to get gateway certificate",
        "无法获取网关证书",
        "请确认网络可用，并请管理员检查网关的 TLS 服务。",
    ),
    (
        "Gateway certificate validation failed",
        "网关证书验证失败",
        "请管理员核对网关证书和配置中的指纹。",
    ),
    (
        "certificate verify failed",
        "证书验证失败",
        "请检查系统时间，并请管理员核对证书链和指纹。",
    ),
    (
        "Bad certificate sha256 digest",
        "证书指纹格式错误",
        "请检查网关、端口和证书指纹。",
    ),
    (
        "No OTP specified",
        "缺少动态验证码",
        "网关要求动态验证，请联系管理员确认登录方式。",
    ),
    (
        "No password given",
        "缺少登录密码",
        "请在连接配置中填写密码并保存。",
    ),
    (
        "sslvpn_login_permission_denied",
        "网关拒绝了登录请求",
        "请核对账号，并让管理员确认 SSL VPN 访问权限。",
    ),
    (
        "Could not authenticate to the gateway",
        "网关身份验证失败",
        "请管理员检查隧道模式、登录域和账号权限。",
    ),
    (
        "Could not authenticate to gateway",
        "网关身份验证失败",
        "请核对用户名和密码，并确认是否需要客户端证书或二次验证。",
    ),
    (
        "Could not authenticate",
        "身份验证失败",
        "请核对账号和密码，并确认账号的 VPN 登录权限。",
    ),
    (
        "authentication failed",
        "身份验证失败",
        "请核对账号和密码，并确认是否需要二次验证。",
    ),
    (
        "login failed",
        "登录失败",
        "请核对账号和密码，并确认账号是否已锁定。",
    ),
    (
        "No cookie given",
        "网关未返回登录会话",
        "请管理员确认登录方式及二次验证要求。",
    ),
    (
        "Failed to retrieve SAML",
        "单点登录失败",
        "请管理员确认是否必须通过浏览器完成登录。",
    ),
    (
        "Connection refused",
        "连接被拒绝",
        "请管理员检查网关端口是否开放，以及 VPN 服务是否运行。",
    ),
    (
        "Connection timed out",
        "连接超时",
        "可切换到手机热点重试，确认当前网络能访问 VPN 网关。",
    ),
    (
        "Operation timed out",
        "请求超时",
        "可切换网络后重试，确认网关能及时响应。",
    ),
    (
        "Network is unreachable",
        "网络不可达",
        "请检查 Wi-Fi 或有线网络连接。",
    ),
    (
        "Connection reset by peer",
        "连接被对端重置",
        "可切换网络重试，并请管理员核对网关的断开记录。",
    ),
    (
        "Broken pipe",
        "连接写入中断",
        "请检查网络稳定性，确认网关是否关闭了会话。",
    ),
    ("getaddrinfo", "地址解析失败", "请检查 DNS 和网络代理设置。"),
    (
        "Proxy response",
        "代理服务器响应异常",
        "请确认网络代理是否允许 VPN 连接。",
    ),
    (
        "unexpected eof while reading",
        "TLS 连接意外结束",
        "可切换网络重试，并请管理员核查网关 TLS 日志。",
    ),
    (
        "wrong version number",
        "TLS 协议版本异常",
        "请管理员检查网关端口和 TLS 服务设置。",
    ),
    (
        "handshake failure",
        "TLS 握手失败",
        "请管理员检查网关 TLS 配置和客户端证书要求。",
    ),
    (
        "no shared cipher",
        "TLS 加密套件不兼容",
        "请管理员核对网关和客户端支持的加密套件。",
    ),
    (
        "SSL_connect",
        "TLS 握手未完成",
        "请管理员检查网关的 TLS 服务、证书和协议版本。",
    ),
    (
        "Error reading from TLS connection",
        "TLS 连接读取失败",
        "请检查网络稳定性和网关会话状态。",
    ),
    (
        "Error writing to TLS connection",
        "TLS 连接写入失败",
        "请检查网络稳定性和网关会话状态。",
    ),
    (
        "VPN allocation request failed",
        "网关未能分配 VPN 资源",
        "请管理员检查 VPN 地址池、并发限制和账号权限。",
    ),
    (
        "Could not get VPN configuration",
        "获取 VPN 配置失败",
        "请管理员检查网关下发的隧道配置和账号权限。",
    ),
    (
        "Could not start tunnel",
        "无法启动 VPN 隧道",
        "请检查相邻报错，并请管理员核对隧道模式和权限。",
    ),
    (
        "Could not log out",
        "未能向网关注销",
        "请查看此前的报错，确认会话中断原因。",
    ),
    (
        "PPP negotiation failed",
        "PPP 协商失败",
        "请管理员检查 PPP 参数和网关隧道配置。",
    ),
    (
        "PPP interface lost",
        "PPP 网卡、隧道 IP 或进程状态连续 3 次异常",
        "正在重启连接。若反复出现，请检查本机网络及其他 VPN。",
    ),
    (
        "PPP echo unavailable",
        "本次连接已改用 PPP 网卡和进程检测",
        "无法启用心跳或网关连续两次在连接初期未回应。手动断开再连接可重新尝试心跳。",
    ),
    (
        "PPP unavailable",
        "未检测到可用的 PPP 隧道",
        "正在重启连接。若反复出现，请检查前面的 PPP 或登录报错。",
    ),
    (
        "kernel does not support PPP",
        "系统不支持 PPP",
        "请管理员检查系统 PPP 组件是否可用。",
    ),
    (
        "Could not get route to gateway",
        "无法获取网关路由",
        "请检查本机默认路由和其他 VPN 连接。",
    ),
    (
        "Could not get current default route",
        "无法读取默认路由",
        "请确认当前网络有可用的默认网关。",
    ),
    (
        "Could not set route",
        "设置 VPN 路由失败",
        "请检查系统授权和其他 VPN 是否存在路由冲突。",
    ),
    (
        "Could not load configuration file",
        "无法读取连接配置",
        "请先停止重连，在连接配置中重新保存后再连接。",
    ),
    (
        "not spawned with root privileges",
        "客户端缺少管理员权限",
        "请重新连接并完成系统管理员授权。",
    ),
    (
        "Operation not permitted",
        "系统不允许执行此操作",
        "请检查系统授权和公司设备的管理策略。",
    ),
    (
        "Permission denied",
        "操作被拒绝",
        "请核对系统授权和 VPN 访问权限。",
    ),
    (
        "No such file or directory",
        "找不到所需文件或组件",
        "请检查 openfortivpn、pppd 及本机配置文件。",
    ),
    (
        "Protocol violation with EOF",
        "连接在协议交互中意外结束",
        "请管理员检查网关返回的响应和连接日志。",
    ),
    (
        "Protocol error",
        "网关协议错误",
        "请管理员核查网关与客户端的协议兼容性。",
    ),
    (
        "Connection closed",
        "连接被关闭",
        "请检查相邻的网络、认证或 TLS 错误。",
    ),
    (
        "InvalidCertificate",
        "服务器证书无效",
        "请管理员检查证书链、网关名称和有效期。",
    ),
];

fn code_after<'a>(line: &'a str, marker: &str, len: usize, hex: bool) -> Option<&'a str> {
    let rest = line
        .split_once(marker)?
        .1
        .trim_start_matches([' ', ':', '=']);
    let value = rest.split(|c: char| !c.is_ascii_alphanumeric()).next()?;
    (value.len() == len
        && value.bytes().all(|b| {
            if hex {
                b.is_ascii_hexdigit()
            } else {
                b.is_ascii_digit()
            }
        }))
    .then_some(value)
}

pub fn diagnose(s: &str) -> Option<(&'static str, Detail)> {
    let lower = s.to_ascii_lowercase();
    let error = [
        "error:",
        "exception:",
        "fatal:",
        "warn:",
        "library not loaded",
        "ssl_connect:",
        "connection refused",
        "timed out",
        "no route to host",
        "pppd:",
        "failed",
        "invalidcertificate",
        "could not authenticate",
        "ppp unavailable",
        "no otp specified",
        "permission denied",
        "operation not permitted",
        "no such file or directory",
    ]
    .iter()
    .any(|m| lower.contains(m));
    if !error {
        return None;
    }
    // Ignore wrapped certificate instructions and certificate metadata.
    let body = lower.strip_prefix("error:").unwrap_or(&lower).trim();
    if [
        "--trusted-cert",
        "trusted-cert",
        "or add this line",
        "gateway certificate:",
        "subject:",
        "issuer:",
        "sha256 digest:",
        "if you trust it",
    ]
    .iter()
    .any(|m| body.starts_with(m))
    {
        return None;
    }
    let http = [
        "http status code",
        "http status",
        "http/1.1 ",
        "http/1.0 ",
        "http ",
        "http response code",
    ]
    .iter()
    .find_map(|marker| code_after(&lower, marker, 3, false))
    .filter(|code| code.starts_with(['4', '5']));
    let tls = lower
        .split_once("ssl_connect:")
        .and_then(|(_, rest)| code_after(rest, "error:", 8, true))
        .or_else(|| {
            lower.split_once("error:").and_then(|(_, rest)| {
                if rest.contains(":ssl routines:") {
                    code_after(rest, "error:", 8, true)
                } else {
                    None
                }
            })
        });
    static PATTERNS: std::sync::LazyLock<Vec<String>> =
        std::sync::LazyLock::new(|| RULES.iter().map(|r| r.0.to_ascii_lowercase()).collect());
    let rule = PATTERNS
        .iter()
        .position(|p| lower.contains(p))
        .map(|i| &RULES[i]);
    let (phrase, title, hint) = if let Some(rule) = rule {
        *rule
    } else if let Some(status) = http {
        match status {
            "401" => ("", "网关要求身份验证", "请核对登录凭据和二次验证要求。"),
            "403" => ("", "网关拒绝访问", "请管理员检查 VPN 权限和访问策略。"),
            "429" => ("", "请求过于频繁", "请停止重连，稍后再试。"),
            _ => (
                "",
                "网关返回 HTTP 错误",
                "请管理员根据 HTTP 状态码检查网关日志。",
            ),
        }
    } else if lower.contains("certificate") && lower.contains("error:") {
        (
            "certificate",
            "证书处理出错",
            "请管理员检查证书链、有效期和配置中的指纹。",
        )
    } else if lower.contains("pppd:") && (lower.contains("error") || lower.contains("failed")) {
        (
            "pppd",
            "PPP 进程出错",
            "请管理员检查本机 PPP 组件和隧道设置。",
        )
    } else if lower.contains("error:") || lower.contains("exception:") || lower.contains("fatal:") {
        (
            "",
            "未识别的客户端错误",
            "请复制详情并提供相邻的运行记录，便于管理员排查。",
        )
    } else {
        return None;
    };
    let mut reasons = vec![];
    if let Some(code) = http {
        reasons.push(format!("HTTP {code}"));
    }
    if let Some(code) = tls {
        reasons.push(format!("OpenSSL error:{}", code.to_ascii_uppercase()));
    }
    if !phrase.is_empty() {
        let stage = [
            "SSL_connect",
            "connect",
            "getaddrinfo",
            "pppd",
            "socket",
            "execv",
            "forkpty",
            "ssl_read",
            "ssl_write",
        ]
        .into_iter()
        .find(|stage| {
            body.starts_with(&format!("{}:", stage.to_ascii_lowercase()))
                && !stage.eq_ignore_ascii_case(phrase)
        });
        reasons.push(match stage {
            Some(prefix) => format!("{prefix}: {phrase}"),
            None => phrase.to_owned(),
        });
    }
    if reasons.is_empty() {
        reasons.push("ERROR · 原文包含未识别的字段，已隐藏".to_owned());
    }
    Some((
        title,
        Detail {
            reason: reasons.join(" · "),
            hint,
        },
    ))
}
