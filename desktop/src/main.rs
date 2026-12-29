#![cfg_attr(windows, windows_subsystem = "windows")]
mod art;
mod backend;
mod dashboard;
#[cfg(target_os = "macos")]
mod keychain;
#[cfg(target_os = "macos")]
mod mac_menu;
mod menu;
mod profile;
mod time_filter;
mod traffic;
#[cfg(windows)]
mod windows_tray;

use art::*;
use backend::{Kind, Status};
use eframe::egui::{self, *};
use profile::Profile;
const C: Align2 = Align2::CENTER_CENTER;
const L: Align2 = Align2::LEFT_CENTER;
const R: Align2 = Align2::RIGHT_CENTER;
use std::{
    sync::mpsc::{Receiver, Sender, channel},
    time::Duration,
};

fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    if windows_tray::restore_existing() {
        return Ok(());
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("embedded application icon");
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size([800., 616.])
            .with_min_inner_size([740., 605.])
            .with_max_inner_size([1100., 900.]),
        ..Default::default()
    };
    eframe::run_native(
        "TunnelMend",
        options,
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}

fn style(ctx: &Context) {
    ctx.set_visuals(Visuals::light());
    ctx.style_mut(|s| {
        s.visuals.selection.bg_fill = rgb(172, 233, 219);
        s.visuals.widgets.active.bg_stroke = Stroke::new(1_f32, TEAL);
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1_f32, TEAL);
        s.visuals.widgets.inactive.bg_stroke = Stroke::new(1_f32, PALE);
        s.visuals.extreme_bg_color = rgb(249, 251, 252);
        s.visuals.override_text_color = Some(INK);
        s.spacing.interact_size.y = 36.;
    });
    let mut fonts = FontDefinitions::default();
    #[cfg(target_os = "macos")]
    let paths = [
        "/System/Library/Fonts/STHeiti Light.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
    ];
    #[cfg(windows)]
    let paths = [
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
    ];
    if let Some(buf) = paths.iter().find_map(|p| std::fs::read(p).ok()) {
        fonts
            .font_data
            .insert("cjk".into(), FontData::from_owned(buf).into());
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .push("cjk".into());
        ctx.set_fonts(fonts);
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Home,
    Traffic,
    Settings,
    Events,
    #[cfg(target_os = "macos")]
    Guide,
}
enum Command {
    Poll,
    Switch(bool),
    #[cfg(target_os = "macos")]
    Save(Box<(Profile, Profile)>),
    #[cfg(target_os = "macos")]
    Install,
    #[cfg(target_os = "macos")]
    Authorize(bool),
    Quit,
}
struct Reply {
    state: Result<Status, String>,
    action: Option<Result<(), String>>,
}
#[derive(Clone, Copy, Default, PartialEq)]
enum Quit {
    #[default]
    Idle,
    WaitingForAction,
    Stopping,
    Confirmed,
}

struct App {
    quit: Quit,
    #[cfg(target_os = "macos")]
    menu_target: Option<objc2::rc::Retained<mac_menu::MenuTarget>>,
    #[cfg(windows)]
    menu_target: Option<windows_tray::Tray>,
    tab: Tab,
    profile: Profile,
    form: Profile,
    state: Status,
    dashboard: dashboard::Dashboard,
    ready: bool,
    busy: bool,
    #[cfg(target_os = "macos")]
    saving: bool,
    message: Option<(bool, String)>,
    tx: Sender<Command>,
    rx: Receiver<Reply>,
}

impl App {
    fn new(ctx: &Context) -> Self {
        style(ctx);
        let loaded = Profile::load(&backend::config());
        let message = loaded.as_ref().err().map(|err| (true, err.clone()));
        let profile = loaded.unwrap_or_else(|_| Profile::blank());
        let (tx, requests) = channel();
        let (replies, rx) = channel();
        let repaint = ctx.clone();
        let (traffic_tx, views) =
            traffic::start(ctx.clone(), backend::config().with_file_name("traffic-v1"));
        let dashboard = dashboard::Dashboard::new(traffic_tx.clone(), views);
        std::thread::spawn(move || {
            let mut cmd = Command::Poll;
            loop {
                let action = match cmd {
                    Command::Switch(start) => Some(backend::switch(start)),
                    Command::Poll => None,
                    #[cfg(target_os = "macos")]
                    Command::Save(profiles) => {
                        Some(profiles.0.save(&backend::config(), &profiles.1))
                    }
                    #[cfg(target_os = "macos")]
                    Command::Install => Some(backend::install()),
                    #[cfg(target_os = "macos")]
                    Command::Authorize(enable) => Some(backend::authorize(enable)),
                    Command::Quit => Some(backend::status().and_then(|s| {
                        if s.running {
                            backend::switch(false)
                        } else {
                            Ok(())
                        }
                    })),
                };
                let mut state = backend::status();
                let sample = state.as_mut().ok().and_then(|s| s.traffic.take());
                let _ = traffic_tx.send(traffic::Request::Sample(
                    sample,
                    chrono::Utc::now().timestamp_millis(),
                ));
                let waiting = state.as_ref().is_ok_and(|s| s.running && !s.connected);
                if replies.send(Reply { state, action }).is_err() {
                    break;
                }
                repaint.request_repaint();
                #[cfg(windows)]
                windows_tray::wake_hidden();
                cmd = match requests.recv_timeout(Duration::from_secs(if waiting { 1 } else { 4 }))
                {
                    Ok(c) => c,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Command::Poll,
                    Err(_) => break,
                };
            }
        });
        Self {
            quit: Quit::Idle,
            #[cfg(target_os = "macos")]
            menu_target: mac_menu::MenuTarget::install(ctx),
            #[cfg(windows)]
            menu_target: None,
            tab: Tab::Home,
            profile: profile.clone(),
            form: profile,
            state: Status::default(),
            dashboard,
            ready: false,
            busy: false,
            #[cfg(target_os = "macos")]
            saving: false,
            message,
            tx,
            rx,
        }
    }

    fn request_quit(&mut self) {
        if self.quit != Quit::Idle {
            return;
        }
        self.tab = Tab::Home;
        self.message = None;
        if self.busy {
            // Wait for any existing authorization prompt. Do not start a
            // second stop if the first is already in progress.
            self.quit = Quit::WaitingForAction;
        } else if self.tx.send(Command::Quit).is_ok() {
            self.quit = Quit::Stopping;
            self.busy = true;
        } else {
            self.message = Some((true, "后台无响应，未能确认 VPN 已断开".into()));
        }
    }

    fn poll(&mut self) {
        self.dashboard.poll();
        while let Ok(reply) = self.rx.try_recv() {
            let verified = reply
                .state
                .as_ref()
                .is_ok_and(|s| !s.running && !s.connected);
            self.ready = true;
            self.state = reply.state.unwrap_or_else(|error| Status {
                error: Some(error),
                ..Default::default()
            });
            if let Some(result) = reply.action {
                self.busy = false;
                self.message = result.err().map(|e| (true, e));
                #[cfg(target_os = "macos")]
                if std::mem::take(&mut self.saving) && self.message.is_none() {
                    match Profile::load(&backend::config()) {
                        Ok(profile) => {
                            self.form = profile.clone();
                            self.profile = profile;
                            if self.quit == Quit::Idle {
                                self.tab = Tab::Home;
                                self.message = Some((
                                    false,
                                    "配置已保存，连接时将从 macOS 钥匙串读取密码".into(),
                                ));
                            }
                        }
                        Err(e) => self.message = Some((true, e)),
                    }
                }
                if self.quit != Quit::Idle {
                    let previous = std::mem::take(&mut self.quit);
                    if self.message.is_some() {
                        // The user cancelled authorization or stopping failed.
                        continue;
                    }
                    if verified {
                        self.quit = Quit::Confirmed;
                        break;
                    }
                    if previous == Quit::WaitingForAction && self.state.running {
                        self.request_quit();
                    } else {
                        self.message = Some((true, "尚未确认 VPN 已断开，已取消退出".into()));
                    }
                }
            }
        }
    }

    fn menu_state(&self) -> menu::State {
        use menu::State::*;
        if self.quit != Quit::Idle {
            Quitting
        } else if self.busy {
            Busy
        } else if !self.ready {
            Loading
        } else if self.state.connected {
            Connected
        } else if self.state.running {
            Reconnecting
        } else if self.state.error.is_some() {
            Unavailable
        } else if self.profile != self.form || self.profile.validate().is_err() {
            Setup
        } else {
            Disconnected
        }
    }

    fn menu_action(&mut self, action: menu::Action) {
        use menu::Action;
        match action {
            Action::Quit => self.request_quit(),
            #[cfg(target_os = "macos")]
            Action::Refresh => {
                let _ = self.tx.send(Command::Poll);
                self.message = None;
            }
            #[cfg(target_os = "macos")]
            Action::Home | Action::Events | Action::Help => {
                self.tab = match action {
                    Action::Events => Tab::Events,
                    Action::Help => Tab::Guide,
                    _ => Tab::Home,
                };
                self.message = None;
                self.menu_action(Action::Show);
            }
            Action::Settings => {
                self.message = None;
                self.tab = Tab::Settings;
                self.menu_action(Action::Show);
            }
            Action::Show => {
                if let Some(menu) = &self.menu_target {
                    menu.show();
                }
            }
            Action::Switch(_) => {
                // Never reverse the user's intent if a fresh poll arrived while
                // the menu was open.
                if self.menu_state().action() != Some(action) {
                    return;
                }
                self.toggle();
                if !self.busy {
                    self.menu_action(Action::Show);
                }
            }
        }
    }

    fn header(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        p.rect_filled(r, 0, WHITE);
        p.hline(r.x_range(), r.bottom(), Stroke::new(1_f32, PALE));
        let y = r.center().y;
        logo(&p, pos2(45., y));
        text(&p, pos2(74., y), L, "TunnelMend", 22., INK);
        for (i, (tab, name)) in [
            (Tab::Home, "连接概览"),
            (Tab::Traffic, "流量看板"),
            (Tab::Settings, "连接配置"),
            (Tab::Events, "运行记录"),
        ]
        .into_iter()
        .enumerate()
        {
            let c = pos2(r.right() - 427. + i as f32 * 103., y);
            let b = Rect::from_center_size(c, vec2(94., 36.));
            let response = hit(ui, b, name);
            let selected = tab == self.tab;
            if selected || response.hovered() {
                p.rect_filled(
                    b,
                    10,
                    if selected {
                        rgb(226, 246, 240)
                    } else {
                        rgb(244, 248, 250)
                    },
                );
            }
            text(&p, c, C, name, 15., if selected { TEAL } else { MUTED });
            if response.clicked() {
                self.tab = tab;
                self.message = None;
            }
        }
        let c = pos2(r.right() - 44., y);
        let refresh = hit(ui, Rect::from_center_size(c, vec2(33., 36.)), "refresh")
            .on_hover_text("刷新连接状态");
        icon(&p, c, 2, if refresh.hovered() { TEAL } else { MUTED });
        if refresh.clicked() {
            let _ = self.tx.send(Command::Poll);
            self.message = None;
        }
    }

    fn toggle(&mut self) {
        if self.busy || !self.ready {
            return;
        }
        #[cfg(target_os = "macos")]
        if self.state.can_install {
            self.busy = self.tx.send(Command::Install).is_ok();
            self.message = None;
            return;
        }
        if !self.state.running {
            if self.form != self.profile {
                self.tab = Tab::Settings;
                self.message = Some((true, "请先保存修改，或重新载入已保存的配置".into()));
                return;
            }
            if let Err(e) = self.profile.validate() {
                self.tab = Tab::Settings;
                self.message = Some((true, e));
                return;
            }
        }
        self.busy = self.tx.send(Command::Switch(!self.state.running)).is_ok();
        self.message = None;
    }

    fn home(&mut self, ui: &mut Ui, body: Rect) {
        let p = ui.painter().clone();
        let hero = Rect::from_min_size(body.min, vec2(body.width(), 228.));
        sky(&p, hero);
        let x = hero.left() + 34.;
        let y = hero.top();
        let (status, caption, action) = if self.quit != Quit::Idle {
            ("正在退出", "正在断开 VPN 并停止自动重连", "请稍候")
        } else if self.busy && self.state.can_install {
            ("正在安装", "正在通过 Homebrew 安装 openfortivpn", "请稍候")
        } else if self.busy && self.state.running {
            ("正在断开", "正在等待后台服务退出", "请稍候")
        } else if self.busy {
            ("正在启动", "正在启动 VPN 服务", "请稍候")
        } else if !self.ready {
            ("正在检测", "正在读取后台服务", "请稍候")
        } else if self.state.connected {
            ("已连接", "VPN 隧道已建立", "断开连接")
        } else if self.state.running {
            ("等待连接", "自动重连运行中，尚未检测到隧道", "停止重连")
        } else if self.state.can_install {
            ("首次使用", "安装 openfortivpn 后即可连接", "安装组件")
        } else if self.state.error.is_some() {
            ("服务不可用", "请检查后台服务和系统权限", "检查配置")
        } else if self.profile.validate().is_err() {
            ("尚未配置", "请填写网关、指纹和账号", "前往配置")
        } else {
            ("未连接", "点击连接，断线后将自动重试", "连接 VPN")
        };
        p.circle_filled(
            pos2(x + 4., y + 38.),
            4.,
            if self.state.connected {
                MINT
            } else {
                rgb(255, 202, 116)
            },
        );
        text(
            &p,
            pos2(x + 18., y + 38.),
            L,
            "SSL VPN",
            14.,
            rgb(186, 223, 224),
        );
        text(&p, pos2(x, y + 83.), L, status, 36., WHITE);
        if self.state.connected && !self.busy && self.quit == Quit::Idle {
            let area = Rect::from_min_size(pos2(x, y + 110.), vec2(340., 30.));
            let link = hit(ui, area, "open traffic").on_hover_text("查看流量看板");
            let summary = self.dashboard.view.current.map_or_else(
                || "VPN 隧道已建立   ·   查看流量看板  ›".to_owned(),
                |[down, up]| {
                    format!(
                        "下载 {}     上传 {}   ›",
                        traffic::speed(down),
                        traffic::speed(up)
                    )
                },
            );
            text(
                &p,
                area.left_center(),
                L,
                summary,
                15.,
                if link.hovered() { MINT } else { WHITE },
            );
            if link.clicked() {
                self.tab = Tab::Traffic;
            }
        } else {
            text(&p, pos2(x, y + 125.), L, caption, 15., rgb(205, 227, 232));
        }
        let btn = Rect::from_min_size(pos2(x, y + 156.), vec2(130., 40.));
        let left = hit(ui, btn, "toggle");
        let center = pos2(hero.right() - 158., hero.center().y);
        let right = hit(
            ui,
            Rect::from_center_size(center, vec2(118., 118.)),
            "power",
        );
        let hover = left.hovered() || right.hovered();
        p.rect_filled(btn, 10, if hover { WHITE } else { MINT });
        text(&p, btn.center(), C, action, 15., rgb(4, 67, 69));
        power(
            &p,
            center,
            hover,
            self.state.connected,
            self.busy,
            ui.input(|i| i.time) as f32,
        );
        if left.clicked() || right.clicked() {
            if self.state.error.is_some() && !self.state.running && !self.state.can_install {
                self.tab = Tab::Settings;
            } else {
                self.toggle();
            }
        }

        let stats = Rect::from_min_size(
            pos2(body.left(), hero.bottom() + 16.),
            vec2(body.width(), 91.),
        );
        card(&p, stats);
        let time = self.state.uptime.as_deref().unwrap_or("--:--:--");
        let mode = if self.state.running {
            "运行中"
        } else if self.state.error.is_some() {
            "未知"
        } else {
            "已停止"
        };
        let address = self.profile.address();
        for (i, (name, value)) in [
            ("服务器网关", address.as_str()),
            ("进程运行时长", time),
            ("自动重连", mode),
        ]
        .into_iter()
        .enumerate()
        {
            let w = stats.width() / 3.;
            let x = stats.left() + i as f32 * w;
            let y = stats.top();
            if i > 0 {
                p.vline(x, y + 22. ..=y + 69., Stroke::new(1_f32, PALE));
            }
            icon(&p, pos2(x + 30., y + 28.), i, TEAL);
            text(&p, pos2(x + 49., y + 28.), L, name, 14., MUTED);
            let short = if value.chars().count() > 22 {
                format!("{}…", value.chars().take(20).collect::<String>())
            } else {
                value.to_owned()
            };
            text(
                &p,
                pos2(x + 22., y + 60.),
                L,
                short,
                17.,
                if i == 2 && self.state.running {
                    TEAL
                } else {
                    INK
                },
            );
            if i == 0 {
                let b = Rect::from_min_size(pos2(x, y), vec2(w, 91.));
                if hit(ui, b, "edit gateway")
                    .on_hover_text(format!("{address}  ·  编辑配置"))
                    .clicked()
                {
                    self.tab = Tab::Settings;
                }
            }
        }
        let activity = Rect::from_min_max(pos2(body.left(), stats.bottom() + 16.), body.max);
        self.events(ui, activity, true);
    }

    fn events(&mut self, ui: &mut Ui, r: Rect, compact: bool) {
        let p = ui.painter().clone();
        card(&p, r);
        let y = r.top() + 27.;
        text(
            &p,
            pos2(r.left() + 22., y),
            L,
            if compact {
                "最近活动"
            } else {
                "运行记录"
            },
            18.,
            INK,
        );
        if compact {
            let more = Rect::from_center_size(pos2(r.right() - 62., y), vec2(94., 28.));
            text(&p, more.center(), C, "查看全部  ›", 14., TEAL);
            if hit(ui, more, "more").clicked() {
                self.tab = Tab::Events;
            }
        } else {
            text(
                &p,
                pos2(r.right() - 22., y),
                R,
                "最新记录在前，错误详情已脱敏",
                14.,
                MUTED,
            );
        }
        let inner = Rect::from_min_max(r.min + vec2(22., 52.), r.max - vec2(20., 9.));
        if self.state.events.is_empty() {
            text(&p, inner.center(), C, "暂无运行记录", 15., MUTED);
            return;
        }
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ScrollArea::vertical()
                .id_salt(("log", compact))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    let n = if compact {
                        (inner.height() / 30.).floor() as usize
                    } else {
                        80
                    };
                    for (index, e) in self.state.events.iter().take(n).enumerate() {
                        let detail = e.detail.as_ref().filter(|_| !compact);
                        let w = inner.width() - 12.;
                        let lines = detail.map(|d| {
                            let wrap = |value: &str, size, color| {
                                ui.painter().layout(
                                    value.to_owned(),
                                    FontId::proportional(size),
                                    color,
                                    w - 35.,
                                )
                            };
                            (
                                wrap(&d.reason, 13.5, rgb(154, 72, 26)),
                                wrap(d.hint, 13.5, MUTED),
                            )
                        });
                        let height = if let Some((reason, hint)) = &lines {
                            51. + reason.size().y + hint.size().y
                        } else if compact {
                            30.
                        } else {
                            40.
                        };
                        let (row, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
                        let y = if detail.is_some() {
                            row.top() + 19.
                        } else {
                            row.center().y
                        };
                        let color = match e.kind {
                            Kind::Good => TEAL,
                            Kind::Warning => rgb(219, 140, 48),
                            Kind::Info => rgb(87, 142, 179),
                        };
                        let p = ui.painter();
                        let x = row.left() + 23.;
                        p.circle_filled(pos2(row.left() + 6., y), 3.6, color);
                        text(p, pos2(x, y), L, e.text, 14.5, INK);
                        let offset = if detail.is_some() { 92. } else { 0. };
                        text(
                            p,
                            pos2(row.right() - offset, y),
                            R,
                            &e.timestamp,
                            13.5,
                            MUTED,
                        );
                        if let Some((reason, hint)) = lines {
                            let hint_y = row.top() + 36. + reason.size().y;
                            p.galley(pos2(x, row.top() + 32.), reason, INK);
                            p.galley(pos2(x, hint_y), hint, MUTED);
                            let rect =
                                Rect::from_center_size(pos2(row.right() - 38., y), vec2(76., 27.));
                            let id = ui.id().with(("copy-error", index, &e.timestamp, e.text));
                            let response = ui
                                .interact(rect, id, Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand);
                            let now = ui.input(|i| i.time);
                            if response.clicked()
                                && let Some(report) = e.report()
                            {
                                ui.ctx().copy_text(report);
                                ui.data_mut(|data| data.insert_temp(id, now + 1.6));
                                ui.ctx().request_repaint_after(Duration::from_millis(1650));
                            }
                            let copied = ui.data(|data| {
                                data.get_temp::<f64>(id).is_some_and(|until| until > now)
                            });
                            p.rect_filled(
                                rect,
                                7.,
                                if response.hovered() {
                                    rgb(212, 242, 235)
                                } else {
                                    rgb(231, 248, 244)
                                },
                            );
                            text(
                                p,
                                rect.center(),
                                C,
                                if copied { "已复制" } else { "复制详情" },
                                13.,
                                TEAL,
                            );
                        }
                        if !compact {
                            p.hline(row.x_range(), row.bottom() - 1., Stroke::new(1_f32, PALE));
                        }
                    }
                });
        });
    }

    #[cfg(target_os = "macos")]
    fn permission_row(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) {
        use backend::Permission::*;
        let p = ui.painter().clone();
        let (title, detail) = match self.state.permission {
            Off => ("Mac 系统授权", "确认一次，今后连接和断开免输 Mac 密码。"),
            Allowed => ("已始终允许", "本机当前用户已授权此版本，未保存 Mac 密码。"),
            Repair => ("需要重新授权", "应用或授权组件已变更，请重新确认。"),
        };
        text(
            &p,
            pos2(x, y - 10.),
            L,
            title,
            15.,
            if self.state.permission == Allowed {
                TEAL
            } else {
                INK
            },
        );
        text(&p, pos2(x, y + 13.), L, detail, 13., MUTED);
        for enable in [true, false] {
            let (label, offset) = match (self.state.permission, enable) {
                (Off, true) => ("始终允许…", 0.),
                (Repair, true) => ("重新授权…", 116.),
                (Allowed | Repair, false) => ("撤销授权…", 0.),
                _ => continue,
            };
            let rect = Rect::from_center_size(pos2(x + w - 54. - offset, y), vec2(108., 34.));
            let disabled = !self.ready || self.busy || (!enable && self.state.running);
            let resp = hit(ui, rect, label);
            p.rect_filled(
                rect,
                8,
                if resp.hovered() && !disabled {
                    rgb(209, 242, 235)
                } else {
                    rgb(236, 244, 245)
                },
            );
            text(
                &p,
                rect.center(),
                C,
                label,
                14.,
                if disabled { MUTED } else { TEAL },
            );
            if resp.clicked() && !self.busy && self.ready {
                if disabled {
                    self.message = Some((true, "请先断开 VPN 再撤销授权".into()));
                } else {
                    self.busy = self.tx.send(Command::Authorize(enable)).is_ok();
                    self.message = Some((false, "请在 macOS 系统窗口中确认授权操作".into()));
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    fn guide(&self, ui: &mut Ui, r: Rect) {
        let p = ui.painter();
        card(p, r);
        let x = r.left() + 32.;
        let y = r.top();
        text(p, pos2(x, y + 35.), L, "TunnelMend 使用指南", 22., INK);
        for (i, (title, detail)) in [
            (
                "连接 VPN",
                "打开「连接 → 连接配置与授权」，填写网关、指纹和账号，保存后连接。",
            ),
            (
                "始终允许",
                "在连接配置中确认一次系统授权。需要撤销时，先断开 VPN，再点「撤销授权」。",
            ),
            (
                "关闭窗口与退出",
                "按 ⌘W 仅保留右上角菜单栏图标，连接和重连继续运行。按 ⌘Q 断开并退出。",
            ),
            (
                "查看活动",
                "按 ⌘2 查看运行记录，点击错误详情可复制排查信息。按 ⌘R 刷新连接状态。",
            ),
            (
                "已连接但无法访问内网",
                "先检查运行记录。若同时使用代理，请确认代理没有接管公司的内网路由。",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let top = y + 66. + i as f32 * 79.;
            p.hline(x..=r.right() - 32., top, Stroke::new(1_f32, PALE));
            text(p, pos2(x, top + 24.), L, title, 16., TEAL);
            text(p, pos2(x, top + 51.), L, detail, 14., INK);
        }
    }

    fn settings(&mut self, ui: &mut Ui, r: Rect) {
        #[cfg(target_os = "macos")]
        if self.saving {
            ui.disable();
        }
        let p = ui.painter().clone();
        card(&p, r);
        let x = r.left() + 32.;
        let y = r.top();
        let w = r.width() - 64.;
        text(&p, pos2(x, y + 36.), L, "连接配置", 22., INK);
        text(&p, pos2(x + w, y + 36.), R, backend::ENGINE, 15., TEAL);
        p.hline(x..=x + w, y + 66., Stroke::new(1_f32, PALE));
        let previous = (
            self.form.host.clone(),
            self.form.port.clone(),
            self.form.cert.clone(),
        );
        field(
            ui,
            pos2(x, y + 87.),
            w - 135.,
            "网关域名或 IPv4",
            "vpn.example.org",
            &mut self.form.host,
            false,
        );
        field(
            ui,
            pos2(x + w - 119., y + 87.),
            119.,
            "端口",
            "443",
            &mut self.form.port,
            false,
        );
        field(
            ui,
            pos2(x, y + 170.),
            w,
            "服务器证书 SHA-256 指纹",
            "向管理员核实后填写 64 位十六进制指纹，不含冒号",
            &mut self.form.cert,
            false,
        );
        if previous
            != (
                self.form.host.clone(),
                self.form.port.clone(),
                self.form.cert.clone(),
            )
        {
            self.form.password.clear();
            self.form.keychain = false;
        }
        let half = (w - 16.) / 2.;
        #[cfg(target_os = "macos")]
        let previous_user = self.form.user.clone();
        field(
            ui,
            pos2(x, y + 253.),
            half,
            "用户名",
            "VPN 登录账号",
            &mut self.form.user,
            false,
        );
        #[cfg(target_os = "macos")]
        if previous_user != self.form.user {
            self.form.password.clear();
            self.form.keychain = false;
        }
        field(
            ui,
            pos2(x + half + 16., y + 253.),
            half,
            "密码",
            if self.form.keychain {
                "已存入钥匙串，输入新密码可更新"
            } else {
                "请输入密码"
            },
            &mut self.form.password,
            true,
        );
        #[cfg(target_os = "macos")]
        self.permission_row(ui, x, y + 370., w);
        #[cfg(windows)]
        {
            text(
                &p,
                pos2(x, y + 368.),
                L,
                "如网关证书已更换，请向管理员核实新指纹。",
                14.,
                MUTED,
            );
        }
        let bottom = r.bottom() - 41.;
        let locked = self.busy || self.state.running || !self.ready;
        let hint = if locked {
            if self.busy {
                "操作进行中，请稍候"
            } else {
                "请先停止连接和重连服务再保存"
            }
        } else if cfg!(target_os = "macos") {
            if self.form.keychain && self.form.password.is_empty() {
                "连接时读取钥匙串，自动重连无需再次确认"
            } else {
                "保存后由 macOS 钥匙串记住 VPN 密码"
            }
        } else {
            "密码以明文保存在受权限保护的本机配置文件中"
        };
        text(&p, pos2(x, bottom), L, hint, 13.5, MUTED);
        for (i, label) in ["重新载入", "保存配置"].into_iter().enumerate() {
            let b = Rect::from_center_size(
                pos2(x + w - 172. + i as f32 * 117., bottom),
                vec2(108., 38.),
            );
            let resp = hit(ui, b, label);
            let fill = if i == 0 {
                rgb(236, 244, 245)
            } else if locked {
                rgb(155, 174, 180)
            } else if resp.hovered() {
                rgb(0, 107, 95)
            } else {
                TEAL
            };
            p.rect_filled(b, 9, fill);
            text(
                &p,
                b.center(),
                C,
                label,
                15.,
                if i == 0 { INK } else { WHITE },
            );
            if resp.clicked() && i == 0 {
                match Profile::load(&backend::config()) {
                    Ok(profile) => {
                        self.profile = profile.clone();
                        self.form = profile;
                        self.message = Some((false, "已重新载入配置".into()));
                    }
                    Err(e) => self.message = Some((true, e)),
                }
            } else if resp.clicked() && !locked {
                #[cfg(target_os = "macos")]
                {
                    let profiles = Box::new((self.form.clone(), self.profile.clone()));
                    self.saving = self.tx.send(Command::Save(profiles)).is_ok();
                    self.busy = self.saving;
                    self.message = Some(if self.saving {
                        (false, "正在保存配置，请留意钥匙串授权提示".into())
                    } else {
                        (true, "无法保存，请重新打开应用".into())
                    });
                }
                #[cfg(windows)]
                match self.form.save(&backend::config(), &self.profile) {
                    Ok(()) => {
                        self.profile = self.form.clone();
                        self.tab = Tab::Home;
                        self.message = Some((false, "配置已保存，点击连接即可启动".into()));
                    }
                    Err(e) => self.message = Some((true, e)),
                }
            }
        }
    }
}
fn hit(ui: &mut Ui, r: Rect, id: impl std::hash::Hash) -> Response {
    ui.interact(r, ui.id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
fn field(
    ui: &mut Ui,
    origin: Pos2,
    w: f32,
    label: &str,
    hint: &str,
    s: &mut String,
    password: bool,
) {
    text(ui.painter(), origin, L, label, 14., MUTED);
    let r = Rect::from_min_size(origin + vec2(0., 17.), vec2(w, 39.));
    ui.put(
        r,
        TextEdit::singleline(s)
            .id_salt(label)
            .password(password)
            .hint_text(hint)
            .font(FontId::proportional(16.))
            .margin(Margin::symmetric(10, 8))
            .desired_width(w - 20.),
    );
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let was_busy = self.busy;
        self.poll();
        {
            if self.menu_target.is_none() {
                #[cfg(target_os = "macos")]
                {
                    self.menu_target = mac_menu::MenuTarget::install(ctx);
                }
                #[cfg(windows)]
                {
                    self.menu_target = windows_tray::Tray::install(ctx, _frame);
                }
            }
            if was_busy && !self.busy && self.message.as_ref().is_some_and(|(error, _)| *error) {
                self.menu_action(menu::Action::Show);
            }
            let action = self.menu_target.as_ref().and_then(|t| t.take_request());
            let key_quit = cfg!(target_os = "macos")
                && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Q));
            if key_quit {
                self.request_quit();
            } else if let Some(action) = action {
                self.menu_action(action);
            }
            if self.quit == Quit::Idle && ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                if let Some(menu) = &self.menu_target {
                    menu.hide();
                } else {
                    self.request_quit();
                }
            }
        }
        if self.quit == Quit::Confirmed {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            // Eframe consumes the close request on the next pass.
            #[cfg(windows)]
            if !ctx.input(|i| i.viewport().close_requested()) {
                windows_tray::wake_hidden();
            }
            return;
        }
        if self.quit != Quit::Idle && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        if self.busy {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        CentralPanel::default()
            .frame(egui::Frame::NONE.fill(rgb(244, 248, 250)))
            .show(ctx, |ui| {
                if self.quit != Quit::Idle {
                    ui.disable();
                }
                let r = ui.max_rect();
                self.header(ui, Rect::from_min_size(r.min, vec2(r.width(), 70.)));
                let body = Rect::from_min_max(r.min + vec2(26., 90.), r.max - vec2(26., 40.));
                match self.tab {
                    Tab::Home => self.home(ui, body),
                    Tab::Traffic => self.dashboard.show(ui, body, &self.state, self.ready),
                    Tab::Settings => self.settings(ui, body),
                    Tab::Events => self.events(ui, body, false),
                    #[cfg(target_os = "macos")]
                    Tab::Guide => self.guide(ui, body),
                }
                let y = r.bottom() - 20.;
                let p = ui.painter();
                let (error, msg) = if let Some((err, m)) = &self.message {
                    (*err, m.as_str())
                } else if let Some(e) = &self.state.error {
                    (true, e.as_str())
                } else {
                    (
                        false,
                        if cfg!(target_os = "macos") {
                            "关闭窗口后可在菜单栏管理 VPN，按 ⌘Q 断开并退出"
                        } else {
                            "关闭窗口后，可在右下角托盘管理 VPN"
                        },
                    )
                };
                text(
                    p,
                    pos2(body.left(), y),
                    L,
                    msg,
                    13.,
                    if error {
                        rgb(180, 65, 43)
                    } else if self.message.is_some() {
                        TEAL
                    } else {
                        MUTED
                    },
                );
                text(
                    p,
                    pos2(body.right(), y),
                    R,
                    format!("{}   ·   v{}", backend::ENGINE, env!("CARGO_PKG_VERSION")),
                    13.,
                    MUTED,
                );
            });
        if let Some(menu) = &self.menu_target {
            menu.update(self.menu_state());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn offline_app() -> (App, Receiver<Command>) {
        let (tx, requests) = channel();
        let (_, rx) = channel();
        let profile = Profile {
            host: "vpn.example.org".into(),
            port: "10443".into(),
            user: "sample".into(),
            password: "demo".into(),
            keychain: false,
            cert: "a".repeat(64),
        };
        (
            App {
                quit: Quit::Idle,
                menu_target: None,
                tab: Tab::Home,
                form: profile.clone(),
                profile,
                state: Status::default(),
                dashboard: dashboard::Dashboard::default(),
                ready: true,
                busy: false,
                #[cfg(target_os = "macos")]
                saving: false,
                message: None,
                tx,
                rx,
            },
            requests,
        )
    }
    #[test]
    fn menu_tracks_service_and_never_reverses_a_stale_click() {
        use menu::{Action, State};
        let (mut app, requests) = offline_app();
        app.ready = false;
        assert_eq!(app.menu_state(), State::Loading);
        assert_eq!(app.menu_state().action(), None);
        app.ready = true;
        assert_eq!(app.menu_state(), State::Disconnected);
        let connect = app.menu_state().action().unwrap();
        app.menu_action(connect);
        assert_eq!(app.menu_state(), State::Busy);
        app.menu_action(connect);
        assert!(matches!(requests.try_recv(), Ok(Command::Switch(true))));
        app.busy = false;
        app.state.running = true;
        assert_eq!(app.menu_state(), State::Reconnecting);
        assert_eq!(app.menu_state().action(), Some(Action::Switch(false)));
        app.state.connected = true;
        assert_eq!(app.menu_state(), State::Connected);
        app.menu_action(connect);
        assert!(requests.try_recv().is_err());
        app.menu_action(app.menu_state().action().unwrap());
        assert!(matches!(requests.try_recv(), Ok(Command::Switch(false))));
        app.menu_action(Action::Quit);
        assert_eq!(app.menu_state(), State::Quitting);
        assert_eq!(app.menu_state().action(), None);
    }

    #[test]
    fn menu_routes_unsaved_changes_to_settings_and_blocks_unavailable_service() {
        use menu::{Action, State};
        let (mut app, requests) = offline_app();
        app.form.password.clear();
        assert_eq!(app.menu_state(), State::Setup);
        app.menu_action(app.menu_state().action().unwrap());
        assert!(app.tab == Tab::Settings);
        app.state.error = Some("unavailable".into());
        app.state.can_install = true;
        assert_eq!(app.menu_state(), State::Unavailable);
        assert_eq!(app.menu_state().action(), None);
        app.menu_action(Action::Switch(true));
        assert!(requests.try_recv().is_err());
    }

    #[test]
    fn quit_needs_confirmed_stop_not_an_old_poll() {
        let (mut app, requests) = offline_app();
        let (tx, rx) = channel();
        app.rx = rx;
        app.state.running = true;
        app.request_quit();
        app.request_quit();
        assert!(matches!(requests.try_recv(), Ok(Command::Quit)));
        assert!(requests.try_recv().is_err());
        tx.send(Reply {
            state: Ok(Status::default()),
            action: None,
        })
        .unwrap();
        app.poll();
        assert!(app.quit == Quit::Stopping && app.busy);
        tx.send(Reply {
            state: Ok(Status::default()),
            action: Some(Ok(())),
        })
        .unwrap();
        app.poll();
        assert!(app.quit == Quit::Confirmed);
    }

    #[test]
    fn cancellation_or_unconfirmed_stop_keeps_window_open() {
        for (action, state) in [
            (Err("cancelled".into()), Ok(Status::default())),
            (
                Ok(()),
                Ok(Status {
                    running: true,
                    ..Status::default()
                }),
            ),
            (Ok(()), Err("unavailable".into())),
        ] {
            let (mut app, _requests) = offline_app();
            let (tx, rx) = channel();
            app.rx = rx;
            app.request_quit();
            tx.send(Reply {
                state,
                action: Some(action),
            })
            .unwrap();
            app.poll();
            assert!(app.quit == Quit::Idle && !app.busy);
            assert!(matches!(app.message, Some((true, _))));
        }
    }

    #[test]
    fn quit_during_start_or_stop_waits_for_inflight_action() {
        for running in [false, true] {
            let (mut app, requests) = offline_app();
            let (tx, rx) = channel();
            app.rx = rx;
            app.busy = true;
            app.request_quit();
            assert!(app.quit == Quit::WaitingForAction && requests.try_recv().is_err());
            tx.send(Reply {
                state: Ok(Status {
                    running,
                    ..Status::default()
                }),
                action: Some(Ok(())),
            })
            .unwrap();
            app.poll();
            if running {
                assert!(matches!(requests.try_recv(), Ok(Command::Quit)));
                assert!(app.quit == Quit::Stopping);
            } else {
                assert!(app.quit == Quit::Confirmed && requests.try_recv().is_err());
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn main_menu_guides_and_activity_have_no_connection_side_effects() {
        let (mut app, requests) = offline_app();
        for (action, page) in [
            (menu::Action::Help, Tab::Guide),
            (menu::Action::Settings, Tab::Settings),
            (menu::Action::Events, Tab::Events),
            (menu::Action::Home, Tab::Home),
        ] {
            app.menu_action(action);
            assert!(app.tab == page);
            assert!(requests.try_recv().is_err());
        }
        app.menu_action(menu::Action::Refresh);
        assert!(matches!(requests.try_recv(), Ok(Command::Poll)));
    }

    #[test]
    fn toggle_dispatches_once_and_can_stop_when_reconnecting() {
        let (mut app, requests) = offline_app();
        app.toggle();
        app.toggle();
        assert!(matches!(requests.try_recv(), Ok(Command::Switch(true))));
        assert!(requests.try_recv().is_err());
        app.busy = false;
        app.state.running = true;
        app.form.password.clear();
        app.toggle();
        assert!(matches!(requests.try_recv(), Ok(Command::Switch(false))));
    }
    #[test]
    fn unsaved_profile_never_connects() {
        let (mut app, requests) = offline_app();
        app.form.host = "new.example.org".into();
        app.toggle();
        assert!(requests.try_recv().is_err());
        assert!(app.tab == Tab::Settings);
    }
    #[test]
    fn clicking_error_details_copies_only_the_safe_report() {
        use std::io::Write;
        let mut sample = tempfile::NamedTempFile::new().unwrap();
        writeln!(
            sample,
            "ERROR: connect: Connection refused username=alice password=secret"
        )
        .unwrap();
        let (mut app, _requests) = offline_app();
        app.state.events = backend::logs(sample.path());
        let ctx = Context::default();
        let mut frame = |events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(740., 605.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default()
                        .frame(egui::Frame::NONE)
                        .show(ctx, |ui| {
                            app.events(
                                ui,
                                Rect::from_min_max(pos2(26., 90.), pos2(714., 565.)),
                                false,
                            );
                        });
                },
            )
            .platform_output
            .commands
        };
        let pos = pos2(645., 161.);
        frame(vec![]);
        let mut click = |pressed| {
            frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ])
        };
        click(true);
        let commands = click(false);
        assert!(commands.iter().any(|cmd|matches!(cmd,egui::OutputCommand::CopyText(s) if s.contains("Connection refused") && s.contains("连接被拒绝") && !s.contains("secret") && !s.contains("alice"))));
    }

    #[test]
    fn clickable_power_and_settings_navigation() {
        let (mut app, requests) = offline_app();
        let ctx = Context::default();
        let frame = |app: &mut App, events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800., 616.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        app.header(ui, Rect::from_min_size(Pos2::ZERO, vec2(800., 70.)));
                        app.home(ui, Rect::from_min_max(pos2(26., 90.), pos2(774., 576.)));
                    });
            });
        };
        frame(&mut app, vec![]);
        let click = |app: &mut App, pos: Pos2| {
            for pressed in [true, false] {
                frame(
                    app,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        };
        click(&mut app, pos2(476., 35.));
        assert!(app.tab == Tab::Traffic);
        assert!(requests.try_recv().is_err());
        click(&mut app, pos2(373., 35.));
        assert!(app.tab == Tab::Home);
        click(&mut app, pos2(616., 204.));
        assert!(matches!(requests.try_recv(), Ok(Command::Switch(true))));
        click(&mut app, pos2(579., 35.));
        assert!(app.tab == Tab::Settings);
    }
}
