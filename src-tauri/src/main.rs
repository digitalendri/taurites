#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    webview::WebviewWindowBuilder, window::WindowBuilder, LogicalPosition, LogicalSize, Manager, WebviewUrl
};

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![buka_ai])
        .setup(|app| {
            let base = app.path().app_data_dir()?;

            // 1. Jendela Utama (Hanya untuk UI)
            let window = WindowBuilder::new(app, "main")
                .title("Menu AI")
                .inner_size(350.0, 750.0) // Lebar sidebar saja
                .resizable(false)
                .build()?;

            let ui_webview = tauri::webview::WebviewBuilder::new("ui", WebviewUrl::App("index.html".into()))
                .data_directory(base.join("ui_data"));
            
            window.add_child(
                ui_webview,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(350.0, 750.0),
            )?;

            Ok(())
        })
        .on_window_event(|window, event| {
            // Saat jendela utama digeser, geser juga jendela AI
            if let tauri::WindowEvent::Moved(pos) = event {
                if window.label() == "main" {
                    if let Some(ai_win) = window.app_handle().get_webview_window("ai_window") {
                        let _ = ai_win.set_position(tauri::PhysicalPosition::new(pos.x + 350, pos.y));
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[tauri::command]
fn buka_ai(url: String, akun_id: String, app: tauri::AppHandle) -> Result<(), String> {
    let base = app.path().app_data_dir().unwrap();
    let win_name = "ai_window"; 

    // 1. Jika jendela AI sudah terbuka, cukup ganti URL-nya
    if let Some(win) = app.get_webview_window(win_name) {
        let _ = win.navigate(url.parse().unwrap());
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }

    // 2. Dapatkan posisi jendela utama
    let main_win = app.get_window("main").unwrap();
    let pos = main_win.outer_position().unwrap_or(tauri::PhysicalPosition::new(0, 0));

    // 3. Buat jendela AI menggunakan WebviewWindowBuilder
    let _ai_window = WebviewWindowBuilder::new(&app, win_name, WebviewUrl::External(url.parse().unwrap()))
        .title("AI")
        .inner_size(850.0, 750.0)
        .position((pos.x + 350) as f64, pos.y as f64)
        .decorations(false) // Tanpa border, menyatu dengan UI
        .data_directory(base.join(format!("data_{}", akun_id))) // Data (cookie) per akun
        .on_navigation(|_| true) // Izinkan Login Google
        .build()
        .map_err(|e| e.to_string())?;

    Ok(())
}
