//! Automatic updates from GitHub Releases.
//!
//! A few seconds after starting, and then every 6 hours, the app asks GitHub for the
//! newest release's `latest.json`. If there is a newer version, it asks you whether to
//! install it. Updates are signed: the app only installs files signed with the project's
//! private key (see RELEASING.md), so nobody else can push a fake update.

use crate::{app_state, broadcast, tray};
use serde::Serialize;
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::{Update, UpdaterExt};

const FIRST_CHECK_AFTER: Duration = Duration::from_secs(20);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub checking: bool,
    /// The newer version, if there is one.
    pub available: Option<String>,
    pub notes: Option<String>,
    pub installing: bool,
    /// 0..1 while downloading.
    pub progress: Option<f64>,
    pub error: Option<String>,
    /// Milliseconds since 1970.
    pub last_checked: Option<i64>,
}

#[derive(Default)]
pub struct UpdateState {
    pub status: std::sync::Mutex<Status>,
    update: std::sync::Mutex<Option<Update>>,
    /// Versions we already asked about, so we don't keep asking.
    asked: std::sync::Mutex<std::collections::HashSet<String>>,
}

pub fn status(app: &AppHandle) -> Status {
    app_state(app).update.status.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn available_version(app: &AppHandle) -> Option<String> {
    status(app).available
}

fn set_status(app: &AppHandle, f: impl FnOnce(&mut Status)) {
    {
        let state = app_state(app);
        let mut s = state.update.status.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut s);
    }
    broadcast(app);
}

/// Asks GitHub if there's a newer version.
pub async fn check(app: &AppHandle) -> Status {
    if status(app).checking || status(app).installing {
        return status(app);
    }
    set_status(app, |s| {
        s.checking = true;
        s.error = None;
    });
    let store = app_state(app).store.clone();
    let handle = app.clone();
    let result = async {
        app.updater_builder()
            // Save settings right before the installer closes the app.
            .on_before_exit(move || {
                store.flush();
                handle.cleanup_before_exit();
            })
            .build()?
            .check()
            .await
    }
    .await;
    let had_update_before = available_version(app).is_some();
    match result {
        Ok(found) => {
            let info = found.as_ref().map(|u| (u.version.clone(), u.body.clone()));
            *app_state(app).update.update.lock().unwrap_or_else(|e| e.into_inner()) = found;
            set_status(app, |s| {
                s.checking = false;
                s.available = info.as_ref().map(|i| i.0.clone());
                s.notes = info.and_then(|i| i.1).filter(|n| !n.trim().is_empty());
                s.last_checked = Some(chrono::Utc::now().timestamp_millis());
            });
        }
        Err(e) => {
            let msg = friendly_error(&e.to_string());
            set_status(app, |s| {
                s.checking = false;
                s.error = Some(msg);
                s.last_checked = Some(chrono::Utc::now().timestamp_millis());
            });
        }
    }
    if had_update_before != available_version(app).is_some() {
        tray::refresh(app);
    }
    status(app)
}

fn friendly_error(e: &str) -> String {
    let lower = e.to_lowercase();
    if lower.contains("pubkey") || lower.contains("public key") || lower.contains("base64") {
        "Automatic updates aren't set up in this copy of the app yet.".into()
    } else if lower.contains("404") || lower.contains("could not fetch a valid release json") {
        "No update information is published yet.".into()
    } else if lower.contains("signature") {
        "The update's signature didn't match, so it was not installed.".into()
    } else if lower.contains("dns") || lower.contains("connect") || lower.contains("timed out") || lower.contains("network") {
        "Couldn't reach GitHub. Check your internet.".into()
    } else {
        format!("Couldn't check for updates: {e}")
    }
}

/// Downloads and installs the update. On Windows the installer closes the app,
/// updates it, and opens it again.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let update = app_state(app).update.update.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(update) = update else {
        return Err("There's no update to install. Click \"Check for updates\" first.".into());
    };
    if status(app).installing {
        return Ok(());
    }
    set_status(app, |s| {
        s.installing = true;
        s.progress = Some(0.0);
        s.error = None;
    });
    app_state(app).store.flush();

    let mut downloaded: u64 = 0;
    let mut last_sent = 0.0f64;
    let h = app.clone();
    let result = update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                if let Some(total) = total.filter(|t| *t > 0) {
                    let p = (downloaded as f64 / total as f64).min(1.0);
                    if p - last_sent >= 0.05 || p >= 1.0 {
                        last_sent = p;
                        set_status(&h, |s| s.progress = Some(p));
                    }
                }
            },
            || {},
        )
        .await;
    match result {
        Ok(()) => {
            // Windows never gets here (the installer already closed the app).
            app.restart();
        }
        Err(e) => {
            let msg = friendly_error(&e.to_string());
            set_status(app, |s| {
                s.installing = false;
                s.progress = None;
                s.error = Some(msg.clone());
            });
            Err(msg)
        }
    }
}

pub fn show_error(app: &AppHandle, msg: &str) {
    app.dialog()
        .message(msg)
        .title("Desktop Widgets update")
        .kind(MessageDialogKind::Error)
        .show(|_| {});
}

/// Asks once per version: "Install now?"
fn ask(app: &AppHandle, version: &str) {
    let first_time = app_state(app).update.asked.lock().unwrap_or_else(|e| e.into_inner()).insert(version.to_string());
    if !first_time {
        return;
    }
    let current = app.package_info().version.to_string();
    let h = app.clone();
    app.dialog()
        .message(format!(
            "Desktop Widgets {version} is available (you have {current}).\n\n\
             Install it now? The app closes for a few seconds and then opens again.\n\
             You can also install it later from the tray menu or Settings."
        ))
        .title("Update available")
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom("Install now".into(), "Later".into()))
        .show(move |yes| {
            if yes {
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = install(&h).await {
                        show_error(&h, &e);
                    }
                });
            }
        });
}

/// Checks in the background: shortly after start, then every 6 hours.
pub fn start_background_checks(app: &AppHandle) {
    // When running from source (`npm run dev`) don't offer to replace the installed app.
    if cfg!(debug_assertions) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK_AFTER).await;
        loop {
            let s = check(&app).await;
            if let Some(v) = s.available {
                ask(&app, &v);
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}
