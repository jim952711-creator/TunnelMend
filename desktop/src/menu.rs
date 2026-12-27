#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Switch(bool),
    Settings,
    #[cfg(target_os = "macos")]
    Home,
    #[cfg(target_os = "macos")]
    Events,
    #[cfg(target_os = "macos")]
    Help,
    #[cfg(target_os = "macos")]
    Refresh,
    Show,
    Quit,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Loading,
    Disconnected,
    Connected,
    Reconnecting,
    Setup,
    Unavailable,
    Busy,
    Quitting,
}

impl State {
    pub fn action(self) -> Option<Action> {
        self.labels().3
    }

    pub fn labels(self) -> (&'static str, &'static str, &'static str, Option<Action>) {
        match self {
            Self::Loading => ("正在检测", "shield", "正在检测…", None),
            Self::Disconnected => (
                "未连接",
                "shield.slash",
                "连接 VPN",
                Some(Action::Switch(true)),
            ),
            Self::Connected => (
                "已连接",
                "checkmark.shield.fill",
                "断开 VPN",
                Some(Action::Switch(false)),
            ),
            Self::Reconnecting => (
                "正在连接或重试",
                "arrow.triangle.2.circlepath",
                "停止重连",
                Some(Action::Switch(false)),
            ),
            Self::Setup => ("需要配置", "shield", "打开连接配置", Some(Action::Settings)),
            Self::Unavailable => (
                "服务不可用",
                "exclamationmark.triangle",
                "请检查服务状态",
                None,
            ),
            Self::Busy => ("正在处理", "hourglass", "请稍候…", None),
            Self::Quitting => ("正在退出", "hourglass", "正在停止服务…", None),
        }
    }
}
