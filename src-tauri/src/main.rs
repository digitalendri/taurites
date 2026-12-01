#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, LogicalPosition, LogicalSize, Manager,
    WebviewUrl, WebviewWindowBuilder,
};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![ganti_ai])
        .setup(|app| {
            let base = app.path().app_data_dir()?;

            // 1. Jendela Utama
            let window = WindowBuilder::new(app, "main")
                .title("Menu AI - Tauri")
                .inner_size(1200.0, 750.0)
                .build()?;

            // 2. Webview Kiri (UI)
            let ui_webview = WebviewBuilder::new("ui", WebviewUrl::App("index.html".into()))
                .data_directory(base.join("ui_data"));
            
            window.add_child(
                ui_webview,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(400.0, 750.0),
            )?;

            // 3. Webview Tengah (AI)
            let ai_webview = WebviewBuilder::new("ai", WebviewUrl::External("https://dola.com".parse().unwrap()))
                .data_directory(base.join("ai_data"))
                // Izinkan navigasi ke domain mana saja (termasuk login Google)
                .on_navigation(|url| {
                    println!("Navigasi ke: {}", url);
                    true // Selalu izinkan
                });

            window.add_child(
                ai_webview,
                LogicalPosition::new(400.0, 0.0),
                LogicalSize::new(800.0, 750.0),
            )?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[tauri::command]
fn ganti_ai(url: String, window: tauri::Window) -> Result<(), String> {
    if let Some(webview) = window.get_webview("ai") {
        // Beri jeda sedikit agar WebView siap menerima perintah
        let _ = webview.navigate(url.parse().unwrap());
        return Ok(());
    }
    Err("Webview AI tidak ditemukan".into())
}
