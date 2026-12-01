#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{
    atomic::{AtomicU32, Ordering},
    Mutex,
};
use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, LogicalPosition, LogicalSize, Manager,
    WebviewUrl, WindowEvent,
};

// Lebar panel UI di kiri (bisa diubah dari JS lewat perintah atur_lebar_ui)
static UI_W: AtomicU32 = AtomicU32::new(450);
// Label webview AI yang sedang ditampilkan
static AKTIF: Mutex<String> = Mutex::new(String::new());

// Atur ulang posisi & ukuran semua webview sesuai ukuran jendela saat ini.
// Webview AI yang tidak aktif digeser jauh keluar layar (tetap hidup, sesi tetap).
fn relayout(window: &tauri::Window) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = match window.inner_size() {
        Ok(s) => s.to_logical::<f64>(scale),
        Err(_) => return,
    };
    let ui_w = UI_W.load(Ordering::Relaxed) as f64;
    let aktif = AKTIF.lock().unwrap().clone();

    for wv in window.webviews() {
        let label = wv.label().to_string();
        if label == "ui" {
            let _ = wv.set_position(LogicalPosition::new(0.0, 0.0));
            let _ = wv.set_size(LogicalSize::new(ui_w, size.height));
        } else if label.starts_with("ai_") {
            let x = if label == aktif { ui_w } else { -20000.0 };
            let _ = wv.set_position(LogicalPosition::new(x, 0.0));
            let _ = wv.set_size(LogicalSize::new((size.width - ui_w).max(1.0), size.height));
        }
    }
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![buka_ai, atur_lebar_ui])
        .setup(|app| {
            let base = app.path().app_data_dir()?;

            // 1. Jendela utama
            let window = WindowBuilder::new(app, "main")
                .title("Menu AI - Tauri")
                .inner_size(1200.0, 750.0)
                .build()?;

            // 2. Webview UI (kiri)
            let ui = WebviewBuilder::new("ui", WebviewUrl::App("index.html".into()))
                .data_directory(base.join("ui_data"));
            window.add_child(
                ui,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(450.0, 750.0),
            )?;

            // 3. Ikuti perubahan ukuran jendela (maximize, tarik sudut, dll.)
            let w = window.clone();
            window.on_window_event(move |e| {
                if let WindowEvent::Resized(_) = e {
                    relayout(&w);
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// Satu akun = satu webview dengan folder data (cookie) sendiri.
// Dibuat saat pertama dibuka, setelah itu hanya ditampilkan/disembunyikan.
// Harus async: membuat webview dari perintah sinkron bisa membuat app macet di Windows.
#[tauri::command]
async fn buka_ai(url: String, akun_id: String, app: tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_window("main")
        .ok_or_else(|| "jendela utama tidak ditemukan".to_string())?;
    let label = format!("ai_{}", akun_id);

    if window.get_webview(&label).is_none() {
        let base = app.path().app_data_dir().map_err(|e| e.to_string())?;
        let parsed = url.parse::<tauri::Url>().map_err(|e| e.to_string())?;
        let builder = WebviewBuilder::new(label.clone(), WebviewUrl::External(parsed))
            .data_directory(base.join(&label));
        window
            .add_child(
                builder,
                LogicalPosition::new(-20000.0, 0.0),
                LogicalSize::new(800.0, 700.0),
            )
            .map_err(|e| e.to_string())?;
    }

    *AKTIF.lock().unwrap() = label;
    relayout(&window);
    Ok(())
}

#[tauri::command]
async fn atur_lebar_ui(lebar: f64, app: tauri::AppHandle) -> Result<(), String> {
    UI_W.store(lebar.max(100.0) as u32, Ordering::Relaxed);
    if let Some(window) = app.get_window("main") {
        relayout(&window);
    }
    Ok(())
}
