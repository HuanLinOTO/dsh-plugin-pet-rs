//! 系统托盘：tray-icon crate（三端兼容）。
//!
//! 对应 main.js L314-374 的 trayIcon() + buildMenu()。

use dsh_pet_core::i18n::{t, tr};
use dsh_pet_core::Config;
use std::sync::Mutex;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

/// 托盘菜单动作
#[derive(Debug, Clone)]
pub enum TrayAction {
    OpenGui,
    ToggleBubble,
    ToggleSound,
    TestSound,
    ScaleUp,
    ScaleDown,
    ScaleReset,
    Quit,
}

/// 托盘菜单项 ID（用于事件匹配）
struct MenuIds {
    open_gui: MenuId,
    toggle_bubble: MenuId,
    sound: MenuId,
    test_sound: MenuId,
    scale_up: MenuId,
    scale_down: MenuId,
    scale_reset: MenuId,
    quit: MenuId,
}

/// 全局存储菜单项 ID（tray-icon 的事件回调是全局静态的）
static MENU_IDS: Mutex<Option<MenuIds>> = Mutex::new(None);

pub struct TrayUi {
    _icon: TrayIcon,
    sound_item: CheckMenuItem,
}

impl TrayUi {
    pub fn set_sound_on(&self, sound_on: bool) {
        self.sound_item.set_checked(sound_on);
    }
}

/// 创建托盘图标和菜单。
///
/// 返回 `(TrayIcon, Vec<TrayAction>)` — TrayIcon 必须存活，Vec 用于收集初始化时的动作（通常为空）。
/// 后续菜单事件通过 `tray_icon::menu::MenuEvent::receiver()` 全局通道获取。
pub fn create(sound_on: bool, bubble_visible: bool, scale: f32) -> Option<TrayUi> {
    let icon = load_tray_icon();

    let menu = Menu::new();
    let open_gui = MenuItem::new(t("tray.open_gui"), true, None);
    let toggle_bubble = MenuItem::new(
        if bubble_visible {
            t("tray.hide_bubble")
        } else {
            t("tray.show_bubble")
        },
        true,
        None,
    );
    let sound = CheckMenuItem::new(t("tray.sound"), true, sound_on, None);
    let test_sound = MenuItem::new(t("tray.test_sound"), true, None);
    let sep1 = PredefinedMenuItem::separator();
    let size = (scale * 100.0) as u32;
    let scale_label = MenuItem::new(
        tr("tray.scale_label", &[("size", &size.to_string())]),
        false,
        None,
    );
    let scale_up = MenuItem::new(format!("  {}", t("tray.scale_up")), true, None);
    let scale_down = MenuItem::new(format!("  {}", t("tray.scale_down")), true, None);
    let default_pct = (Config::SCALE_DEFAULT * 100.0) as u32;
    let scale_reset = MenuItem::new(
        format!(
            "  {}",
            tr("tray.scale_reset", &[("percent", &default_pct.to_string())])
        ),
        true,
        None,
    );
    let sep2 = PredefinedMenuItem::separator();
    let quit = MenuItem::new(t("tray.quit"), true, None);

    let _ = menu.append(&open_gui);
    let _ = menu.append(&toggle_bubble);
    let _ = menu.append(&sound);
    let _ = menu.append(&test_sound);
    let _ = menu.append(&sep1);
    let _ = menu.append(&scale_label);
    let _ = menu.append(&scale_up);
    let _ = menu.append(&scale_down);
    let _ = menu.append(&scale_reset);
    let _ = menu.append(&sep2);
    let _ = menu.append(&quit);

    // 存储菜单项 ID 供事件匹配
    {
        let mut ids = MENU_IDS.lock().unwrap();
        *ids = Some(MenuIds {
            open_gui: open_gui.id().clone(),
            toggle_bubble: toggle_bubble.id().clone(),
            sound: sound.id().clone(),
            test_sound: test_sound.id().clone(),
            scale_up: scale_up.id().clone(),
            scale_down: scale_down.id().clone(),
            scale_reset: scale_reset.id().clone(),
            quit: quit.id().clone(),
        });
    }

    let tray = TrayIconBuilder::new()
        .with_tooltip(t("app.title"))
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .build()
        .ok()?;

    Some(TrayUi {
        _icon: tray,
        sound_item: sound,
    })
}

/// 尝试从全局 MenuEvent 通道轮询一个托盘动作
pub fn poll_action() -> Option<TrayAction> {
    let event = MenuEvent::receiver().try_recv().ok()?;
    let ids = MENU_IDS.lock().unwrap();
    let ids = ids.as_ref()?;
    let action = if event.id == ids.open_gui {
        TrayAction::OpenGui
    } else if event.id == ids.toggle_bubble {
        TrayAction::ToggleBubble
    } else if event.id == ids.sound {
        TrayAction::ToggleSound
    } else if event.id == ids.test_sound {
        TrayAction::TestSound
    } else if event.id == ids.scale_up {
        TrayAction::ScaleUp
    } else if event.id == ids.scale_down {
        TrayAction::ScaleDown
    } else if event.id == ids.scale_reset {
        TrayAction::ScaleReset
    } else if event.id == ids.quit {
        TrayAction::Quit
    } else {
        return None;
    };
    Some(action)
}

/// 加载托盘图标（从内嵌 PNG）
fn load_tray_icon() -> Icon {
    let png = include_bytes!("../../../assets/tray-icon.png");
    let img = image::load_from_memory(png)
        .expect("托盘图标 PNG 损坏")
        .to_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).expect("托盘图标 RGBA 转换失败")
}
