// AppKit needs the main thread. Use an isolated menu, never connect to a VPN.
#[cfg(target_os = "macos")]
#[path = "../src/mac_menu.rs"]
#[allow(dead_code)]
mod mac_menu;
#[cfg(target_os = "macos")]
#[path = "../src/menu.rs"]
#[allow(dead_code)]
mod menu;

#[cfg(not(target_os = "macos"))]
fn main() {}
#[cfg(target_os = "macos")]
fn main() {
    use menu::{Action, State};
    use objc2::sel;
    use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
    use objc2_foundation::MainThreadMarker;
    let mtm = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(mtm);
    let bar = NSMenu::new(mtm);
    let app_entry = NSMenuItem::new(mtm);
    bar.addItem(&app_entry);
    let menu = NSMenu::new(mtm);
    let quit = NSMenuItem::new(mtm);
    // SAFETY: all AppKit objects and actions are on the main thread.
    unsafe {
        quit.setAction(Some(sel!(terminate:)));
        menu.addItem(&quit);
        app_entry.setSubmenu(Some(&menu));
        app.setMainMenu(Some(&bar));
        let target = mac_menu::MenuTarget::install(&eframe::egui::Context::default()).unwrap();
        let section = |index| bar.itemAtIndex(index).unwrap().submenu().unwrap();
        for (index, title) in [(1, "连接"), (2, "窗口"), (3, "活动"), (4, "帮助")] {
            assert_eq!(section(index).title().to_string(), title);
        }
        assert_eq!(
            section(4).itemAtIndex(0).unwrap().title().to_string(),
            "TunnelMend 使用指南"
        );
        target.update(State::Connected);
        assert_eq!(
            section(1).itemAtIndex(1).unwrap().title().to_string(),
            "断开 VPN"
        );
        for (m, i, action) in [
            (1, 1, Action::Switch(false)),
            (1, 3, Action::Settings),
            (2, 1, Action::Home),
            (3, 0, Action::Events),
            (3, 1, Action::Refresh),
            (4, 0, Action::Help),
        ] {
            section(m).performActionForItemAtIndex(i);
            assert_eq!(target.take_request(), Some(action));
        }
        target.update(State::Disconnected);
        section(1).performActionForItemAtIndex(1);
        assert_eq!(target.take_request(), Some(Action::Switch(true)));
        menu.performActionForItemAtIndex(0);
        assert_eq!(target.take_request(), Some(Action::Quit));
        println!(
            "PASS: native menus, connection states, settings, guide, events, refresh and quit"
        );
    }
}
