//! The tray icon (bottom-right of the taskbar, near the clock) and its menu.

use crate::app_state;
use crate::widgets::SPECS;
use tauri::image::Image;
use tauri::menu::{CheckMenuItemBuilder, Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};

const TRAY_ID: &str = "main";

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let state = app_state(app);
    let s = state.store.get().clone();
    // 16 widgets is too many for one menu, so they go in a "Widgets" submenu.
    let mut sub = SubmenuBuilder::new(app, "Widgets");
    for sp in SPECS.iter() {
        sub = sub.item(
            &CheckMenuItemBuilder::with_id(format!("toggle:{}", sp.kind), sp.title)
                .checked(s.widget(sp.kind).enabled)
                .build(app)?,
        );
    }
    let mut m = MenuBuilder::new(app)
        .item(&MenuItemBuilder::with_id("settings", "Settings…").build(app)?)
        .separator()
        .item(&sub.build()?)
        .separator()
        .item(&CheckMenuItemBuilder::with_id("lock", "Lock widget positions").checked(s.locked).build(app)?)
        .item(&CheckMenuItemBuilder::with_id("autostart", "Start with Windows").checked(s.start_with_windows).build(app)?)
        .item(&MenuItemBuilder::with_id("reset", "Reset widget positions").build(app)?);
    if let Some(v) = crate::updater::available_version(app) {
        m = m.separator().item(&MenuItemBuilder::with_id("update", format!("Install update (version {v})…")).build(app)?);
    }
    m.separator().item(&MenuItemBuilder::with_id("quit", "Quit Desktop Widgets").build(app)?).build()
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_menu(app)?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .tooltip("Desktop Widgets")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                crate::open_settings(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Rebuilds the menu so its ticks match the settings.
pub fn refresh(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id(TRAY_ID), build_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
}
