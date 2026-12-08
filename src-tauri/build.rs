// Lists every command the pages can call. Tauri then creates an "allow-..." permission for
// each one, and capabilities/*.json decide which window may use which command. Anything
// not listed in a window's capability file is refused.
const COMMANDS: &[&str] = &[
    "get_settings",
    "update_settings",
    "search_city",
    "get_weather",
    "get_claude_status",
    "get_calendar",
    "calendar_add",
    "calendar_remove",
    "get_news",
    "news_set_preset",
    "news_add",
    "news_remove",
    "spotify_connect",
    "spotify_disconnect",
    "spotify_state",
    "spotify_control",
    "choose_photos",
    "clear_photos",
    "open_settings",
    "open_external",
    "show_widget_menu",
    "get_battery",
    "get_system_stats",
    "get_notes","save_notes","get_todos","save_todos","get_sun_air","get_rates","get_notion","notion_set_done","notion_connect","notion_disconnect","check_update",
    "install_update",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
