#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    window::WindowBuilder, webview::WebviewBuilder, LogicalPosition, LogicalSize, Manager, WebviewUrl,
};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![buka_ai])
        .setup(|app| {
            let base = app.path().app_data_dir()?;

            // 1. Jendela Utama (Kiri: UI, Kanan: Kosong untuk AI)
            let window = WindowBuilder::new(app, "main")
                .title("Menu AI - Tauri")
                .inner_size(1200.0, 750.0)
                .build()?;

            // Webview UI di sebelah kiri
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

#[tauri::command]
fn buka_ai(url: String, akun_id: String, window: tauri::Window) -> Result<(), String> {
    let base = window.app_handle().path().app_data_dir().unwrap();
    let view_name = format!("ai_{}", akun_id);

    // Jika WebView belum ada, buat baru
    if window.get_webview(&view_name).is_none() {
        let webview = WebviewBuilder::new(&view_name, WebviewUrl::External(url.parse().unwrap()))
            .data_directory(base.join(&view_name))
            .on_navigation(|_| true);

        // Tambahkan WebView ke Jendela Utama
        window.add_child(
            webview,
            LogicalPosition::new(350.0, 0.0), // Posisi di kanan UI
            LogicalSize::new(850.0, 750.0),
        ).map_err(|e| e.to_string())?;
    }

    // Sembunyikan semua WebView yang berawalan "ai_", lalu tampilkan yang dipilih
    for wv in window.webviews() {
        if wv.label().starts_with("ai_") {
            if wv.label() == view_name {
                let _ = wv.set_position(LogicalPosition::new(350.0, 0.0));
                let _ = wv.set_size(LogicalSize::new(850.0, 750.0));
                let _ = wv.show();
            } else {
                let _ = wv.hide();
            }
        }
    }

    Ok(())
}
