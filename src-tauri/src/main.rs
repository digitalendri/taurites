#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, LogicalPosition, LogicalSize, Manager,
    WebviewUrl,
};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![ganti_ai])
        .setup(|app| {
            let base = app.path().app_data_dir()?;

            // 1. Buat Jendela Utama (Kosong)
            let window = WindowBuilder::new(app, "main")
                .title("Menu AI - Tauri")
                .inner_size(1200.0, 750.0)
                .build()?;

            // 2. Webview Kiri: UI Sidebar & Panel Kanan (index.html)
            let ui_webview = WebviewBuilder::new("ui", WebviewUrl::App("index.html".into()))
                .data_directory(base.join("ui_data"));
            
            window.add_child(
                ui_webview,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(400.0, 750.0), // Lebar 400px untuk sidebar + prompt
            )?;

            // 3. Webview Tengah: Area AI (Mulai dengan Dola)
            let ai_webview = WebviewBuilder::new("ai", WebviewUrl::External("https://www.dola.com/chat".parse().unwrap()))
                .data_directory(base.join("ai_data"));

            window.add_child(
                ai_webview,
                LogicalPosition::new(400.0, 0.0),
                LogicalSize::new(800.0, 750.0), // Sisa layar untuk AI
            )?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// Fungsi untuk mengganti URL AI dari UI
#[tauri::command]
fn ganti_ai(url: String, window: tauri::Window) -> Result<(), String> {
    if let Some(webview) = window.get_webview("ai") {
        let _ = webview.navigate(url.parse().unwrap());
        return Ok(());
    }
    Err("Webview AI tidak ditemukan".into())
}
