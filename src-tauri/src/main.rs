#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, LogicalPosition, LogicalSize, Manager,
    WebviewUrl,
};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![buka_ai, atur_lebar_ai])
        .setup(|app| {
            let base = app.path().app_data_dir()?;

            // 1. Buat Jendela Utama
            let window = WindowBuilder::new(app, "main")
                .title("Menu AI - Tauri")
                .inner_size(1200.0, 750.0)
                .build()?;

            // 2. WebView Kiri (UI)
            let ui_webview = WebviewBuilder::new("ui", WebviewUrl::App("index.html".into()))
                .data_directory(base.join("ui_data"));
            
            window.add_child(
                ui_webview,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(350.0, 750.0),
            )?;

            // 3. WebView Kanan (AI)
            let ai_webview = WebviewBuilder::new("ai", WebviewUrl::External("https://dola.com".parse().unwrap()))
                .data_directory(base.join("ai_data"))
                .on_navigation(|_| true);

            window.add_child(
                ai_webview,
                LogicalPosition::new(350.0, 0.0),
                LogicalSize::new(850.0, 750.0),
            )?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[tauri::command]
fn buka_ai(url: String, akun_id: String, window: tauri::Window) -> Result<(), String> {
    if let Some(webview) = window.get_webview("ai") {
        // Sembunyikan dulu agar tidak berkedip, lalu arahkan ke URL baru
        let _ = webview.navigate(url.parse().unwrap());
        return Ok(());
    }
    Ok(())
}

#[tauri::command]
fn atur_lebar_ai(lebar: f64, window: tauri::Window) -> Result<(), String> {
    if let Some(webview) = window.get_webview("ai") {
        let _ = webview.set_position(LogicalPosition::new(350.0, 0.0));
        let _ = webview.set_size(LogicalSize::new(lebar, 750.0));
        return Ok(());
    }
    Ok(())
}
