#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, LogicalPosition, LogicalSize, Manager,
    WebviewUrl,
};

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            // Folder dasar untuk data (cookie) tiap akun
            let base = app.path().app_data_dir()?;

            // Satu jendela, tanpa webview bawaan
            let window = WindowBuilder::new(app, "main")
                .title("Tes 2 Webview - 2 akun terpisah")
                .inner_size(1200.0, 700.0)
                .resizable(false)
                .build()?;

            let url = "https://accounts.google.com";

            // Dua webview berdampingan, masing-masing punya folder data sendiri
            for (i, name) in ["akun1", "akun2"].iter().enumerate() {
                let builder =
                    WebviewBuilder::new(*name, WebviewUrl::External(url.parse().unwrap()))
                        .data_directory(base.join(*name));
                window.add_child(
                    builder,
                    LogicalPosition::new(600.0 * i as f64, 0.0),
                    LogicalSize::new(600.0, 700.0),
                )?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
