#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, LogicalPosition, LogicalSize, Manager,
    WebviewUrl,
};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![ganti_akun])
        .setup(|app| {
            let base = app.path().app_data_dir()?;

            let window = WindowBuilder::new(app, "main")
                .title("Menu AI - Tauri")
                .inner_size(1200.0, 750.0)
                .build()?;

            // 1. Webview Kiri (UI)
            let ui_webview = WebviewBuilder::new("ui", WebviewUrl::App("index.html".into()))
                .data_directory(base.join("ui_data"));
            
            window.add_child(
                ui_webview,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(350.0, 750.0),
            )?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// Perintah dari UI untuk membuka/mengganti akun
#[tauri::command]
fn ganti_akun(url: String, akun_id: String, window: tauri::Window) -> Result<(), String> {
    let base = window.app_handle().path().app_data_dir().unwrap();
    let view_name = format!("ai_{}", akun_id);

    // 1. Buat WebView baru jika belum ada
    if window.get_webview(&view_name).is_none() {
        let webview = WebviewBuilder::new(&view_name, WebviewUrl::External(url.parse().unwrap()))
            .data_directory(base.join(&view_name)) // Folder data terpisah
            .on_navigation(|_| true); // Izinkan Google Login

        window.add_child(
            webview,
            LogicalPosition::new(350.0, 0.0),
            LogicalSize::new(850.0, 750.0),
        ).map_err(|e| e.to_string())?;
    }

    // 2. Sembunyikan yang lain, tampilkan yang dipilih
    // PERBAIKAN: webviews() mengembalikan Vec langsung, bukan Option
    let all_webviews = window.webviews();
    for (label, wv) in all_webviews {
        if label.starts_with("ai_") {
            if label == view_name {
                let _ = wv.show();
            } else {
                let _ = wv.hide();
            }
        }
    }

    Ok(())
}
