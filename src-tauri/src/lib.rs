pub mod config;
pub mod force;
pub mod gamepad;
pub mod leds;
pub mod touchpad;
pub mod winmm;
pub mod worker;

use config::{AxesConfig, Settings};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Emitter, Manager, State};
use worker::{WorkerCommand, WorkerEvent, WorkerHandle};

struct AppState {
    worker: Mutex<WorkerHandle>,
}

fn send_cmd(state: &State<AppState>, cmd: WorkerCommand) -> Result<(), String> {
    let guard = state
        .worker
        .lock()
        .map_err(|_| "Estado interno del motor no disponible.".to_string())?;
    guard.send(cmd)
}

#[tauri::command]
fn request_config(state: State<AppState>) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::RequestConfig)
}

#[tauri::command]
fn start_bridge(state: State<AppState>) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::Start)
}

#[tauri::command]
fn stop_bridge(state: State<AppState>) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::Stop)
}

#[tauri::command]
fn update_settings(state: State<AppState>, settings: Settings) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::UpdateSettings(settings))
}

#[tauri::command]
fn restore_defaults(state: State<AppState>) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::Defaults)
}

#[tauri::command]
fn reset_mapping(state: State<AppState>) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::ResetMapping)
}

#[tauri::command]
fn map_button(
    state: State<AppState>,
    button: u32,
    target: Option<String>,
) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::MapButton { button, target })
}

#[tauri::command]
fn capture_button(state: State<AppState>, target: String) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::CaptureButton { target })
}

#[tauri::command]
fn cancel_capture(state: State<AppState>) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::CancelCapture)
}

#[tauri::command]
fn set_axes(state: State<AppState>, axes: AxesConfig) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::SetAxes(axes))
}

#[tauri::command]
fn learn_axis(state: State<AppState>, role: String) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::LearnAxis { role })
}

#[tauri::command]
fn calibrate_pedals(state: State<AppState>) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::Calibrate)
}

#[tauri::command]
fn test_vibration(state: State<AppState>, level: u8) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::TestVibration { level })
}

#[tauri::command]
fn save_profile(state: State<AppState>, name: String) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::SaveProfile { name })
}

#[tauri::command]
fn load_profile(state: State<AppState>, name: String) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::LoadProfile { name })
}

#[tauri::command]
fn delete_profile(state: State<AppState>, name: String) -> Result<(), String> {
    send_cmd(&state, WorkerCommand::DeleteProfile { name })
}

#[tauri::command]
fn import_map(state: State<AppState>, path: String) -> Result<(), String> {
    send_cmd(
        &state,
        WorkerCommand::ImportMap {
            path: PathBuf::from(path),
        },
    )
}

#[tauri::command]
fn export_diagnostics(path: String, content: String) -> Result<(), String> {
    if content.len() > 5_000_000 {
        return Err("El archivo de diagnóstico excede el tamaño máximo permitido.".into());
    }
    let out = PathBuf::from(&path);
    let is_txt = out
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("txt"));
    if !is_txt {
        return Err("Solo se permite exportar archivos .txt.".into());
    }
    fs::write(&out, content).map_err(|e| format!("No se pudo guardar el diagnóstico: {e}"))
}

fn data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("G27Studio")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let handle = app.handle().clone();
            let worker = WorkerHandle::spawn(data_dir(), move |event| match event {
                WorkerEvent::Config(cfg) => {
                    let _ = handle.emit("studio://config", cfg);
                }
                WorkerEvent::Status(st) => {
                    let _ = handle.emit("studio://status", st);
                }
                WorkerEvent::Log { message } => {
                    let _ = handle.emit("studio://log", message);
                }
                WorkerEvent::Error { message } => {
                    let _ = handle.emit("studio://error", message);
                }
            });
            app.manage(AppState {
                worker: Mutex::new(worker),
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                if let Some(state) = window.try_state::<AppState>() {
                    if let Ok(mut w) = state.worker.lock() {
                        w.shutdown();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            request_config,
            start_bridge,
            stop_bridge,
            update_settings,
            restore_defaults,
            reset_mapping,
            map_button,
            capture_button,
            cancel_capture,
            set_axes,
            learn_axis,
            calibrate_pedals,
            test_vibration,
            save_profile,
            load_profile,
            delete_profile,
            import_map,
            export_diagnostics,
        ])
        .run(tauri::generate_context!())
        .expect("Error ejecutando G27 Studio");
}
