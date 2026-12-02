#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    fs,
    sync::{
        atomic::{AtomicU32, Ordering::Relaxed},
        Mutex,
    },
    time::Duration,
};
use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, LogicalPosition as Pos, LogicalSize as Size,
    Manager, WebviewUrl, WindowEvent,
};

const PANEL_W: u32 = 300;
static SIDE_W: AtomicU32 = AtomicU32::new(250); // sidebar kiri (64 saat dilipat)
static RIGHT_W: AtomicU32 = AtomicU32::new(PANEL_W); // panel kanan (0 = tertutup)
static AKTIF: Mutex<String> = Mutex::new(String::new()); // label webview AI yang tampil

const ISI_JS: &str = r#"(function(t){var e=document.activeElement;if(!e||!(e.isContentEditable||/^(TEXTAREA|INPUT)$/.test(e.tagName))){e=document.querySelector('textarea,[contenteditable="true"]');}if(!e)return;e.focus();document.execCommand('insertText',false,t);})(__T__)"#;

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn jendela(app: &tauri::AppHandle) -> Result<tauri::Window, String> {
    app.get_window("main").ok_or_else(|| "jendela utama tidak ditemukan".to_string())
}

fn eval(app: &tauri::AppHandle, label: &str, js: String) {
    if let Some(wv) = app.get_webview(label) {
        let _ = wv.eval(js);
    }
}

// Susun ulang semua webview sesuai ukuran jendela. Yang tak tampil digeser jauh keluar layar.
fn relayout(window: &tauri::Window) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let Ok(px) = window.inner_size() else { return };
    let s = px.to_logical::<f64>(scale);
    let side = SIDE_W.load(Relaxed) as f64;
    let right = RIGHT_W.load(Relaxed) as f64;
    let ai_w = (s.width - side - right).max(1.0);
    let aktif = AKTIF.lock().unwrap().clone();
    for wv in window.webviews() {
        let l = wv.label().to_string();
        let (x, w) = if l == "side" {
            (0.0, side)
        } else if l == "panel" {
            if right > 0.0 { (s.width - right, right) } else { (-20000.0, PANEL_W as f64) }
        } else if l.starts_with("ai_") {
            (if l == aktif { side } else { -20000.0 }, ai_w)
        } else {
            continue;
        };
        let _ = wv.set_position(Pos::new(x, 0.0));
        let _ = wv.set_size(Size::new(w, s.height));
    }
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            buka_ai, atur_sidebar, buka_panel, tutup_panel, isi_prompt, terapkan_tema,
            segarkan_side, siap
        ])
        .setup(|app| {
            let base = app.path().app_data_dir()?;
            let window = WindowBuilder::new(app, "main")
                .title("Ruang AI")
                .inner_size(1280.0, 780.0)
                .visible(false) // tampil setelah UI siap, tanpa layar putih kosong
                .build()?;
            // Dua webview UI (kiri & kanan) berbagi folder data yang sama -> localStorage sama
            for (label, file) in [("side", "index.html"), ("panel", "panel.html")] {
                let wb = WebviewBuilder::new(label, WebviewUrl::App(file.into()))
                    .data_directory(base.join("ui_data"));
                window.add_child(wb, Pos::new(0.0, 0.0), Size::new(300.0, 780.0))?;
            }
            relayout(&window);

            // Langsung muat AI/akun terakhir (paralel dengan UI), tak perlu menunggu JS sidebar
            if let Ok(txt) = fs::read_to_string(base.join("terakhir.json")) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) {
                    if let (Some(u), Some(a)) = (v["url"].as_str(), v["akun"].as_str()) {
                        let _ = bikin_ai(app.handle(), &window, u, a);
                    }
                }
            }

            // Cadangan: kalau UI tak memanggil siap(), jendela tetap ditampilkan setelah 4 detik
            let w2 = window.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(4));
                let _ = w2.show();
            });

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
fn bikin_ai(app: &tauri::AppHandle, window: &tauri::Window, url: &str, akun_id: &str) -> Result<(), String> {
    let label = format!("ai_{}", akun_id);
    if window.get_webview(&label).is_none() {
        let base = app.path().app_data_dir().map_err(|e| e.to_string())?;
        let parsed = url.parse::<tauri::Url>().map_err(|e| e.to_string())?;
        let wb = WebviewBuilder::new(label.clone(), WebviewUrl::External(parsed))
            .data_directory(base.join(&label));
        window
            .add_child(wb, Pos::new(-20000.0, 0.0), Size::new(800.0, 700.0))
            .map_err(|e| e.to_string())?;
    }
    *AKTIF.lock().unwrap() = label;
    relayout(window);
    Ok(())
}

// Harus async: membuat webview dari perintah sinkron bisa membuat app macet di Windows.
#[tauri::command]
async fn buka_ai(url: String, akun_id: String, app: tauri::AppHandle) -> Result<(), String> {
    let window = jendela(&app)?;
    bikin_ai(&app, &window, &url, &akun_id)?;
    if let Ok(base) = app.path().app_data_dir() {
        let _ = fs::create_dir_all(&base);
        let _ = fs::write(
            base.join("terakhir.json"),
            serde_json::json!({ "url": url, "akun": akun_id }).to_string(),
        );
    }
    Ok(())
}

// Dipanggil sidebar setelah tampilannya selesai digambar
#[tauri::command]
async fn siap(app: tauri::AppHandle) -> Result<(), String> {
    jendela(&app)?.show().map_err(|e| e.to_string())
}

#[tauri::command]
async fn atur_sidebar(lebar: f64, app: tauri::AppHandle) -> Result<(), String> {
    SIDE_W.store(lebar.clamp(48.0, 400.0) as u32, Relaxed);
    relayout(&jendela(&app)?);
    Ok(())
}

#[tauri::command]
async fn buka_panel(tab: Option<String>, app: tauri::AppHandle) -> Result<(), String> {
    RIGHT_W.store(PANEL_W, Relaxed);
    relayout(&jendela(&app)?);
    if let Some(t) = tab {
        eval(&app, "panel", format!("setTab({})", js_str(&t)));
    }
    Ok(())
}

#[tauri::command]
async fn tutup_panel(app: tauri::AppHandle) -> Result<(), String> {
    RIGHT_W.store(0, Relaxed);
    relayout(&jendela(&app)?);
    Ok(())
}

// Ketik prompt ke kotak chat AI yang sedang tampil
#[tauri::command]
async fn isi_prompt(teks: String, app: tauri::AppHandle) -> Result<(), String> {
    let label = AKTIF.lock().unwrap().clone();
    eval(&app, &label, ISI_JS.replace("__T__", &js_str(&teks)));
    Ok(())
}

#[tauri::command]
async fn terapkan_tema(tema: String, app: tauri::AppHandle) -> Result<(), String> {
    for l in ["side", "panel"] {
        eval(&app, l, format!("document.documentElement.dataset.tema={}", js_str(&tema)));
    }
    Ok(())
}

#[tauri::command]
async fn segarkan_side(app: tauri::AppHandle) -> Result<(), String> {
    eval(&app, "side", "location.reload()".to_string());
    Ok(())
}
