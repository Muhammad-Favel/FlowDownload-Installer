#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod errors;
use flowdownload_installer::feed::{
    download_ipa_with_progress, fetch_latest_release, AltVersion, DEFAULT_SOURCE_URL,
};
use flowdownload_installer::ipa::prepare_ipa_for_profile;
use flowdownload_installer::profile::InstallProfile;
use flowdownload_installer::sideload::{self, UsbDeviceSummary};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{oneshot, Mutex};

type ReplySlot = Arc<Mutex<Option<(u64, oneshot::Sender<String>)>>>;
struct AppState {
    reply: ReplySlot,
    busy: Mutex<()>,
}
static REQUEST: AtomicU64 = AtomicU64::new(1);
async fn ask(app: AppHandle, slot: ReplySlot, certificate: Option<String>) -> String {
    let id = REQUEST.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = oneshot::channel();
    *slot.lock().await = Some((id, tx));
    let answer = if app
        .emit(
            "install-prompt",
            serde_json::json!({"id":id,"certificate":certificate}),
        )
        .is_ok()
    {
        tokio::time::timeout(std::time::Duration::from_secs(180), rx)
            .await
            .ok()
            .and_then(Result::ok)
    } else {
        None
    };
    slot.lock().await.take();
    if answer.is_none() {
        let _ = app.emit("prompt-expired", id);
    }
    answer.unwrap_or_default()
}

#[tauri::command]
async fn answer_prompt(state: State<'_, AppState>, id: u64, value: String) -> Result<(), String> {
    let mut slot = state.reply.lock().await;
    if slot.as_ref().is_some_and(|(pending, _)| *pending == id) {
        if let Some((_, tx)) = slot.take() {
            return tx.send(value).map_err(|_| "PROMPT_EXPIRED".into());
        }
    }
    Err("PROMPT_EXPIRED".into())
}

#[tauri::command]
fn open_recovery() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let program = "explorer.exe";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let program = "xdg-open";
    std::process::Command::new(program)
        .arg("https://iforgot.apple.com/")
        .spawn()
        .map(|_| ())
        .map_err(|_| "BROWSER".into())
}

#[derive(Clone, Serialize)]
struct ProgressPayload {
    stage: String,
    percent: f32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedInstallState {
    last_installed_at: u64,
    expires_at: u64,
    apple_id: String,
    profile: String,
    version: String,
}

fn install_state_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|dir| dir.join("install-state.json"))
}

#[tauri::command]
fn get_install_state(app: AppHandle) -> Option<SavedInstallState> {
    let path = install_state_path(&app)?;
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn emit_log(app: &AppHandle, log_path: Option<&PathBuf>, line: &str) {
    let _ = app.emit("sideload-log", line.to_string());
    if let Some(path) = log_path {
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{line}");
        }
    }
}

#[tauri::command]
async fn get_latest_release() -> Result<AltVersion, String> {
    let (_app, latest) = fetch_latest_release(DEFAULT_SOURCE_URL)
        .await
        .map_err(|e| errors::classify(&e.to_string(), "RELEASE").to_string())?;
    Ok(latest)
}

#[tauri::command]
async fn list_usb_devices() -> Result<Vec<UsbDeviceSummary>, String> {
    tokio::time::timeout(
        std::time::Duration::from_secs(8),
        sideload::list_usb_devices(),
    )
    .await
    .map_err(|_| "USB_TIMEOUT".to_string())?
    .map_err(|_| "USB_SERVICE".to_string())
}

#[tauri::command]
async fn start_install(
    app: AppHandle,
    state: State<'_, AppState>,
    apple_id: String,
    password: String,
    profile: String,
) -> Result<(), String> {
    let _guard = state.busy.try_lock().map_err(|_| "BUSY".to_string())?;
    let install_profile = match profile.as_str() {
        "3id" => InstallProfile::ThreeId,
        "share-only" => InstallProfile::ShareOnly,
        "core" => InstallProfile::Core,
        "full" => InstallProfile::Full,
        _ => return Err("PROFILE".into()),
    };

    let log_path = app.path().app_log_dir().ok().map(|dir| {
        let _ = fs::create_dir_all(&dir);
        dir.join("installer.log")
    });

    emit_log(
        &app,
        log_path.as_ref(),
        &format!("Starting install (profile: {profile})"),
    );
    let _ = app.emit(
        "sideload-progress",
        ProgressPayload {
            stage: "Fetching release...".into(),
            percent: 3.0,
        },
    );

    let (_meta, latest) = fetch_latest_release(DEFAULT_SOURCE_URL)
        .await
        .map_err(|e| {
            let msg = errors::classify(&e.to_string(), "RELEASE").to_string();
            emit_log(&app, log_path.as_ref(), &msg);
            msg
        })?;

    emit_log(
        &app,
        log_path.as_ref(),
        &format!(
            "Latest release: v{} ({:.1} MB)",
            latest.version,
            latest.size as f64 / 1_000_000.0
        ),
    );

    if !latest
        .sha256
        .as_ref()
        .is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err("CHECKSUM".into());
    }
    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|_| "STORAGE".to_string())?
        .join("FlowDownload");

    let app_dl = app.clone();
    let mut last_pct: i32 = -1;
    let raw_ipa = download_ipa_with_progress(&latest, &cache_dir, |done, total| {
        let ratio = (done as f64 / total.max(1) as f64).clamp(0.0, 1.0);
        let pct = (5.0 + ratio * 20.0) as f32;
        let rounded = pct as i32;
        if rounded != last_pct {
            last_pct = rounded;
            let _ = app_dl.emit(
                "sideload-progress",
                ProgressPayload {
                    stage: format!(
                        "Downloading IPA ({:.1} / {:.1} MB)...",
                        done as f64 / 1_000_000.0,
                        total as f64 / 1_000_000.0
                    ),
                    percent: pct,
                },
            );
        }
    })
    .await
    .map_err(|e| {
        let msg = errors::classify(&e.to_string(), "DOWNLOAD").to_string();
        emit_log(&app, log_path.as_ref(), &msg);
        msg
    })?;

    emit_log(&app, log_path.as_ref(), "IPA ready");
    let _ = app.emit(
        "sideload-progress",
        ProgressPayload {
            stage: "Preparing app bundle...".into(),
            percent: 27.0,
        },
    );

    let raw_clone = raw_ipa.clone();
    let cache_clone = cache_dir.clone();
    let prepared_ipa = tokio::task::spawn_blocking(move || {
        prepare_ipa_for_profile(&raw_clone, install_profile, &cache_clone)
    })
    .await
    .map_err(|_| "BUNDLE".to_string())?
    .map_err(|e| {
        let msg = errors::classify(&e.to_string(), "BUNDLE").to_string();
        emit_log(&app, log_path.as_ref(), &msg);
        msg
    })?;

    let two_fa_slot = state.reply.clone();
    let cert_slot = state.reply.clone();
    let cert_app = app.clone();
    let stopped = Arc::new(std::sync::OnceLock::<&'static str>::new());
    let auth_stop = stopped.clone();
    let cert_stop = stopped.clone();
    let app_for_2fa = app.clone();
    let app_for_prog = app.clone();
    let app_for_log = app.clone();
    let log_path_clone = log_path.clone();

    sideload::sideload_ipa_with_callbacks(
        &prepared_ipa,
        &apple_id,
        &password,
        "https://ani.iloader.app",
        install_profile,
        move || {
            let slot = two_fa_slot.clone();
            let handle = app_for_2fa.clone();
            let stop = auth_stop.clone();
            async move {
                let code = ask(handle, slot, None).await;
                if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
                    let _ = stop.set("CODE_CANCELLED");
                    return String::new();
                }
                code
            }
        },
        move |label| {
            let slot = cert_slot.clone();
            let handle = cert_app.clone();
            let stop = cert_stop.clone();
            async move {
                let allowed = ask(handle, slot, Some(label)).await == "REVOKE";
                if !allowed {
                    let _ = stop.set("CERT_CANCELLED");
                }
                allowed
            }
        },
        move |pct| {
            // isideload reports fractional signing milestones through 0.5.
            let scaled = 50.0 + pct.clamp(0.0, 0.5) * 70.0;
            let _ = app_for_prog.emit(
                "sideload-progress",
                ProgressPayload {
                    stage: if pct >= 0.5 {
                        "Finishing installation over USB"
                    } else {
                        "Signing FlowDownload"
                    }
                    .into(),
                    percent: scaled,
                },
            );
        },
        move |line| {
            emit_log(&app_for_log, log_path_clone.as_ref(), line);
        },
    )
    .await
    .map_err(|e| {
        let code = stopped
            .get()
            .copied()
            .unwrap_or_else(|| errors::classify(&e.to_string(), "SIGN"));
        emit_log(&app, log_path.as_ref(), code);
        code.to_string()
    })?;

    if let Some(state_path) = install_state_path(&app) {
        if let Some(parent) = state_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let saved = SavedInstallState {
            last_installed_at: now,
            expires_at: now + 7 * 86_400,
            apple_id,
            profile,
            version: latest.version,
        };
        if let Ok(json) = serde_json::to_string_pretty(&saved) {
            let _ = fs::write(state_path, json);
        }
    }

    Ok(())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            if let Ok(data_dir) = app.path().app_data_dir() {
                let _ = fs::create_dir_all(&data_dir);
                let _ = std::env::set_current_dir(&data_dir);
            }
            Ok(())
        })
        .manage(AppState {
            reply: Arc::new(Mutex::new(None)),
            busy: Mutex::new(()),
        })
        .invoke_handler(tauri::generate_handler![
            get_latest_release,
            get_install_state,
            list_usb_devices,
            start_install,
            answer_prompt,
            open_recovery
        ])
        .run(tauri::generate_context!())
        .expect("error while running FlowDownload Installer");
}
