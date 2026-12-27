//! Native macOS status item. AppKit callbacks enqueue intent for the egui
//! thread, so the menu and the window share validation, state and one worker.
use eframe::egui::Context;
use objc2::{
    ClassType, DeclaredClass, declare_class, msg_send_id, mutability,
    rc::Retained,
    runtime::{AnyObject, Sel},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSImage, NSMenu, NSMenuItem, NSStatusBar,
    NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{MainThreadMarker, NSObject, NSObjectProtocol, NSString, ns_string};
use std::cell::Cell;

use crate::menu::{Action, State};

pub struct MenuData {
    context: Context,
    pending: Cell<Option<Action>>,
    state: Cell<Option<State>>,
    item: Retained<NSStatusItem>,
    info: Retained<NSMenuItem>,
    toggle: Retained<NSMenuItem>,
    main_toggle: Retained<NSMenuItem>,
    main_info: Retained<NSMenuItem>,
}

declare_class!(
    pub struct MenuTarget;
    unsafe impl ClassType for MenuTarget {
        type Super = NSObject;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "TunnelMendMenuTarget";
    }
    impl DeclaredClass for MenuTarget {
        type Ivars = MenuData;
    }
    unsafe impl NSObjectProtocol for MenuTarget {}
    unsafe impl MenuTarget {
        #[method(disconnectAndQuit:)]
        fn disconnect_and_quit(&self, _sender: &AnyObject) {
            self.enqueue(Action::Quit);
        }

        #[method(showTunnelMend:)]
        fn show_tunnelmend(&self, _sender: &AnyObject) {
            self.show();
        }

        #[method(openSettings:)]
        fn open_settings(&self, _sender: &AnyObject) {self.enqueue(Action::Settings);}
        #[method(openHome:)]
        fn open_home(&self, _sender: &AnyObject) {self.enqueue(Action::Home);}
        #[method(openEvents:)]
        fn open_events(&self, _sender: &AnyObject) {self.enqueue(Action::Events);}
        #[method(showGuide:)]
        fn show_guide(&self, _sender: &AnyObject) {self.enqueue(Action::Help);}
        #[method(refreshVPN:)]
        fn refresh_vpn(&self, _sender: &AnyObject) {self.enqueue(Action::Refresh);}
        #[method(hideWindow:)]
        fn hide_window(&self, _sender: &AnyObject) {self.hide();}
        #[method(minimizeWindow:)]
        fn minimize_window(&self, _sender: &AnyObject) {
            if let Some(window)=NSApplication::sharedApplication(MainThreadMarker::from(self)).keyWindow(){
                window.miniaturize(None);
            }
        }

        #[method(switchVPN:)]
        fn switch_vpn(&self, _sender: &AnyObject) {
            if let Some(action) = self.ivars().state.get().and_then(State::action) {
                self.enqueue(action);
            }
        }
    }
);

impl MenuTarget {
    pub fn install(context: &Context) -> Option<Retained<Self>> {
        let mtm = MainThreadMarker::new()?;
        let app = NSApplication::sharedApplication(mtm);
        // SAFETY: all AppKit work stays on the main thread. The menu's weak
        // target is retained by App. Each action takes one sender argument.
        unsafe {
            let main = app.mainMenu()?;
            let menu = main.itemAtIndex(0)?.submenu()?;
            let items = menu.itemArray();
            let quit = items
                .iter()
                .find(|item| item.action() == Some(sel!(terminate:)))?;
            let bar = NSStatusBar::systemStatusBar();
            let item = bar.statusItemWithLength(NSVariableStatusItemLength);
            item.button(mtm)?;
            let info = NSMenuItem::new(mtm);
            info.setEnabled(false);
            let toggle = NSMenuItem::new(mtm);
            let this = mtm.alloc().set_ivars(MenuData {
                pending: Cell::new(None),
                state: Cell::new(None),
                context: context.clone(),
                item,
                info,
                toggle,
                main_info: NSMenuItem::new(mtm),
                main_toggle: NSMenuItem::new(mtm),
            });
            let target: Retained<Self> = msg_send_id![super(this), init];
            let data = target.ivars();
            let popup = NSMenu::new(mtm);
            popup.setAutoenablesItems(false);
            popup.addItem(&data.info);
            popup.addItem(&NSMenuItem::separatorItem(mtm));
            let bind = |item: &NSMenuItem, action: Sel| {
                item.setAction(Some(action));
                item.setTarget(Some(&target));
            };
            bind(&data.toggle, sel!(switchVPN:));
            popup.addItem(&data.toggle);
            let show = NSMenuItem::new(mtm);
            show.setTitle(ns_string!("打开 TunnelMend"));
            bind(&show, sel!(showTunnelMend:));
            popup.addItem(&show);
            popup.addItem(&NSMenuItem::separatorItem(mtm));
            let exit = NSMenuItem::new(mtm);
            for entry in [quit, &*exit] {
                bind(entry, sel!(disconnectAndQuit:));
                entry.setTitle(ns_string!("断开 VPN 并退出"));
            }
            popup.addItem(&exit);
            data.item.setMenu(Some(&popup));
            let section = |title: &str| {
                let entry = NSMenuItem::new(mtm);
                let menu = NSMenu::new(mtm);
                let name = NSString::from_str(title);
                entry.setTitle(&name);
                menu.setTitle(&name);
                menu.setAutoenablesItems(false);
                entry.setSubmenu(Some(&menu));
                main.addItem(&entry);
                menu
            };
            let add = |menu: &NSMenu, title: &str, action: Sel, key: &str| {
                let item = NSMenuItem::new(mtm);
                item.setTitle(&NSString::from_str(title));
                item.setKeyEquivalent(&NSString::from_str(key));
                bind(&item, action);
                menu.addItem(&item);
            };
            let connection = section("连接");
            data.main_info.setEnabled(false);
            connection.addItem(&data.main_info);
            bind(&data.main_toggle, sel!(switchVPN:));
            connection.addItem(&data.main_toggle);
            connection.addItem(&NSMenuItem::separatorItem(mtm));
            add(&connection, "连接配置与授权…", sel!(openSettings:), ",");
            let window = section("窗口");
            add(&window, "显示主窗口", sel!(showTunnelMend:), "");
            add(&window, "连接概览", sel!(openHome:), "1");
            window.addItem(&NSMenuItem::separatorItem(mtm));
            add(&window, "最小化", sel!(minimizeWindow:), "m");
            add(&window, "关闭窗口，保留菜单栏图标", sel!(hideWindow:), "w");
            let activity = section("活动");
            add(&activity, "运行记录", sel!(openEvents:), "2");
            add(&activity, "刷新连接状态", sel!(refreshVPN:), "r");
            let help = section("帮助");
            add(&help, "TunnelMend 使用指南", sel!(showGuide:), "/");
            add(&help, "管理“始终允许”…", sel!(openSettings:), "");
            app.setHelpMenu(Some(&help));
            target.update(State::Loading);
            Some(target)
        }
    }

    fn enqueue(&self, action: Action) {
        let data = self.ivars();
        if data.pending.get().is_none() || action == Action::Quit {
            data.pending.set(Some(action));
            data.context.request_repaint();
        }
    }

    pub fn take_request(&self) -> Option<Action> {
        self.ivars().pending.take()
    }

    pub fn update(&self, state: State) {
        let data = self.ivars();
        if data.state.replace(Some(state)) == Some(state) {
            return;
        }
        let (label, symbol, action, command) = state.labels();
        let title = NSString::from_str(&format!("TunnelMend · {label}"));
        let mtm = MainThreadMarker::from(self);
        // Template symbols follow the light/dark appearance of the menu bar.
        unsafe {
            data.info.setTitle(&title);
            data.main_info.setTitle(&title);
            for item in [&data.toggle, &data.main_toggle] {
                item.setTitle(&NSString::from_str(action));
                item.setEnabled(command.is_some());
            }
            if let Some(button) = data.item.button(mtm) {
                let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                    &NSString::from_str(symbol),
                    Some(&title),
                );
                if let Some(icon) = image.as_ref() {
                    icon.setTemplate(true);
                }
                button.setTitle(if image.is_some() {
                    ns_string!("")
                } else {
                    ns_string!("VPN")
                });
                button.setImage(image.as_deref());
                button.setToolTip(Some(&title));
            }
        }
    }

    pub fn hide(&self) {
        let app = NSApplication::sharedApplication(MainThreadMarker::from(self));
        app.hide(None);
        // Keep the status item alive, but remove the running app from the Dock.
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    }

    pub fn show(&self) {
        let app = NSApplication::sharedApplication(MainThreadMarker::from(self));
        unsafe {
            if app.activationPolicy() != NSApplicationActivationPolicy::Regular {
                app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
            }
            app.unhide(None);
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
            for window in app.windows().iter() {
                if window.title().to_string() == "TunnelMend" {
                    if window.isMiniaturized() {
                        window.deminiaturize(None);
                    }
                    window.makeKeyAndOrderFront(None);
                    break;
                }
            }
        }
        self.ivars().context.request_repaint();
    }
}
