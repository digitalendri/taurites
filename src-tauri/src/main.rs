#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;
use std::collections::HashMap;
use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, LogicalPosition, LogicalSize, Manager,
    WebviewUrl, Webview,
};

// Menyimpan daftar WebView AI yang sedang aktif
struct WebviewManager(Mutex<HashMap<String, Webview>>);

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(WebviewManager(Mutex::new(HashMap::new())))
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
fn ganti_akun(
    url: String, 
    akun_id: String, 
    window: tauri::Window,
    manager: tauri::State<'_, WebviewManager>
) -> Result<(), String> {
    let base = window.app_handle().path().app_data_dir().unwrap();
    let view_name = format!("ai_{}", akun_id);
    
    let mut views = manager.0.lock().unwrap();

    // 1. Buat WebView baru jika belum ada
    if !views.contains_key(&view_name) {
        let webview = WebviewBuilder::new(&view_name, WebviewUrl::External(url.parse().unwrap()))
            .data_directory(base.join(&view_name))
            .on_navigation(|_| true);

        window.add_child(
            webview,
            LogicalPosition::new(350.0, 0.0), // Posisi X=350 (setelah sidebar)
            LogicalSize::new(850.0, 750.0),   // Sisa lebar layar
        ).map_err(|e| e.to_string())?;

        if let Some(wv) = window.get_webview(&view_name) {
            views.insert(view_name.clone(), wv);
        }
    }

    // 2. Sembunyikan yang lain, tampilkan yang dipilih
    for (label, wv) in views.iter() {
        if label == &view_name {
            let _ = wv.show();
            // Pastikan posisinya benar setiap kali ditampilkan
            let _ = wv.set_position(LogicalPosition::new(350.0, 0.0));
            let _ = wv.set_size(LogicalSize::new(850.0, 750.0));
        } else {
            let _ = wv.hide();
        }
    }

    Ok(())
}
