#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    fs,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        Mutex,
    },
    time::Duration,
};
use tauri::{
    webview::WebviewBuilder, window::WindowBuilder, LogicalPosition as Pos, LogicalSize as Size,
    Manager, WebviewUrl, WindowEvent,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri::webview::NewWindowResponse;
use tauri_plugin_updater::UpdaterExt;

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
    if s.width < 50.0 || s.height < 50.0 {
        return; // jendela diminimalkan
    }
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

static TUTUP_TRAY: AtomicBool = AtomicBool::new(true); // tombol X = sembunyikan ke tray
static POPUP: AtomicU32 = AtomicU32::new(0); // penomoran jendela popup login

fn tampil(app: &tauri::AppHandle) {
    if let Some(w) = app.get_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn toggle(app: &tauri::AppHandle) {
    match app.get_window("main") {
        Some(w) if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false) => {
            let _ = w.hide();
        }
        _ => tampil(app),
    }
}

// Hanya huruf/angka/_/- : mencegah id aneh dipakai sebagai nama folder
fn aman(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn baca_set(base: &Path) -> serde_json::Value {
    fs::read_to_string(base.join("pengaturan.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

// Hapus folder data akun yang sudah dibuang (dilakukan saat app mulai, sebelum folder dipakai)
fn bersihkan_tertunda(base: &Path) {
    let p = base.join("hapus.json");
    let Some(daftar) = fs::read_to_string(&p)
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
    else {
        return;
    };
    let sisa: Vec<String> = daftar
        .into_iter()
        .filter(|l| aman(l) && base.join(l).exists() && fs::remove_dir_all(base.join(l)).is_err())
        .collect();
    let _ = fs::write(&p, serde_json::to_string(&sisa).unwrap_or_else(|_| "[]".into()));
}

fn pasang_shortcut(app: &tauri::AppHandle, combo: &str) -> Result<(), String> {
    let gs = app.global_shortcut();
    if combo.trim().is_empty() {
        let _ = gs.unregister_all();
        return Ok(());
    }
    let sc: Shortcut = combo
        .trim()
        .parse()
        .map_err(|_| "format tidak valid, contoh: Ctrl+Alt+R".to_string())?;
    let _ = gs.unregister_all();
    gs.register(sc).map_err(|e| format!("tidak bisa dipakai ({e})"))
}

fn buka_pengaturan(app: &tauri::AppHandle) {
    RIGHT_W.store(PANEL_W, Relaxed);
    if let Some(w) = app.get_window("main") {
        relayout(&w);
    }
    eval(app, "panel", "setTab('pengaturan');document.getElementById('up').click()".to_string());
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| tampil(app)))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _sc, ev| {
                    if ev.state() == ShortcutState::Pressed {
                        toggle(app);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            buka_ai, atur_sidebar, buka_panel, tutup_panel, isi_prompt, terapkan_tema,
            segarkan_side, siap, hapus_akun, muat_ulang, ambil_pengaturan,
            simpan_pengaturan, cek_update, pasang_update, ganti_url
        ])
        .setup(|app| {
            let base = app.path().app_data_dir()?;
            bersihkan_tertunda(&base);

            // Pengaturan tersimpan: shortcut global & perilaku tombol X
            let set = baca_set(&base);
            TUTUP_TRAY.store(set["tray"].as_bool().unwrap_or(true), Relaxed);
            let _ = pasang_shortcut(app.handle(), set["shortcut"].as_str().unwrap_or("Ctrl+Alt+R"));

            // Ikon tray
            let m_buka = MenuItem::with_id(app, "buka", "Buka Ruang AI", true, None::<&str>)?;
            let m_upd = MenuItem::with_id(app, "upd", "Periksa pembaruan", true, None::<&str>)?;
            let m_out = MenuItem::with_id(app, "out", "Keluar", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&m_buka, &m_upd, &m_out])?;
            let mut tb = TrayIconBuilder::new()
                .tooltip("Ruang AI")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "buka" => tampil(app),
                    "upd" => {
                        tampil(app);
                        buka_pengaturan(app);
                    }
                    "out" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = ev
                    {
                        tampil(tray.app_handle());
                    }
                });
            if let Some(ic) = app.default_window_icon() {
                tb = tb.icon(ic.clone());
            }
            tb.build(app)?;
            let window = WindowBuilder::new(app, "main")
                .title("Ruang AI")
                .inner_size(1280.0, 780.0)
                .visible(false) // tampil setelah UI siap, tanpa layar putih kosong
                .build()?;
            // Dua webview UI (kiri & kanan) berbagi folder data yang sama -> localStorage sama
            for (label, file) in [("side", "index.html"), ("panel", "panel.html")] {
                let wb = WebviewBuilder::new(label, WebviewUrl::App(file.into()))
                    .data_directory(base.join("ui_data"))
                    .disable_drag_drop_handler();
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
            window.on_window_event(move |e| match e {
                WindowEvent::Resized(_) => relayout(&w),
                WindowEvent::CloseRequested { api, .. } => {
                    if TUTUP_TRAY.load(Relaxed) {
                        api.prevent_close();
                        let _ = w.hide();
                    }
                }
                _ => {}
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// Satu akun = satu webview dengan folder data (cookie) sendiri.
fn bikin_ai(app: &tauri::AppHandle, window: &tauri::Window, url: &str, akun_id: &str) -> Result<(), String> {
    if !aman(akun_id) {
        return Err("id akun tidak valid".into());
    }
    let label = format!("ai_{}", akun_id);
    if window.get_webview(&label).is_none() {
        let base = app.path().app_data_dir().map_err(|e| e.to_string())?;
        let parsed = url.parse::<tauri::Url>().map_err(|e| e.to_string())?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err("hanya alamat http/https yang diizinkan".into());
        }
        let app2 = app.clone();
        let wb = WebviewBuilder::new(label.clone(), WebviewUrl::External(parsed))
            .data_directory(base.join(&label))
            // Login via popup (mis. "Continue with Google") butuh jendela popup yang berbagi sesi
            .on_new_window(move |url, features| {
                if !matches!(url.scheme(), "http" | "https" | "about") {
                    return NewWindowResponse::Deny;
                }
                let n = POPUP.fetch_add(1, Relaxed);
                match tauri::WebviewWindowBuilder::new(
                    &app2,
                    format!("popup_{}", n),
                    WebviewUrl::External("about:blank".parse().unwrap()),
                )
                .window_features(features)
                .on_document_title_changed(|w, t| {
                    let _ = w.set_title(&t);
                })
                .build()
                {
                    Ok(window) => NewWindowResponse::Create { window },
                    Err(_) => NewWindowResponse::Deny,
                }
            });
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

// Tutup webview akun; folder datanya dihapus saat app dibuka berikutnya
#[tauri::command]
async fn hapus_akun(akun_id: String, app: tauri::AppHandle) -> Result<(), String> {
    if !aman(&akun_id) {
        return Err("id akun tidak valid".into());
    }
    let window = jendela(&app)?;
    let label = format!("ai_{}", akun_id);
    if let Some(wv) = window.get_webview(&label) {
        let _ = wv.close();
    }
    {
        let mut a = AKTIF.lock().unwrap();
        if *a == label {
            a.clear();
        }
    }
    relayout(&window);
    let base = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let mut daftar: Vec<String> = fs::read_to_string(base.join("hapus.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    daftar.push(label);
    let _ = fs::write(
        base.join("hapus.json"),
        serde_json::to_string(&daftar).unwrap_or_else(|_| "[]".into()),
    );
    Ok(())
}

#[tauri::command]
async fn muat_ulang(app: tauri::AppHandle) -> Result<(), String> {
    let label = AKTIF.lock().unwrap().clone();
    eval(&app, &label, "location.reload()".to_string());
    Ok(())
}

#[tauri::command]
async fn ambil_pengaturan(app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    let base = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let v = baca_set(&base);
    Ok(serde_json::json!({
        "shortcut": v["shortcut"].as_str().unwrap_or("Ctrl+Alt+R"),
        "tray": v["tray"].as_bool().unwrap_or(true),
        "versi": app.package_info().version.to_string(),
    }))
}

#[tauri::command]
async fn simpan_pengaturan(shortcut: String, tray: bool, app: tauri::AppHandle) -> Result<(), String> {
    pasang_shortcut(&app, &shortcut)?;
    TUTUP_TRAY.store(tray, Relaxed);
    let base = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let _ = fs::create_dir_all(&base);
    fs::write(
        base.join("pengaturan.json"),
        serde_json::json!({ "shortcut": shortcut.trim(), "tray": tray }).to_string(),
    )
    .map_err(|e| e.to_string())
}

// Kosong = tidak ada pembaruan; selain itu = nomor versi baru
#[tauri::command]
async fn cek_update(app: tauri::AppHandle) -> Result<String, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    match updater.check().await.map_err(|e| e.to_string())? {
        Some(u) => Ok(u.version.clone()),
        None => Ok(String::new()),
    }
}

#[tauri::command]
async fn pasang_update(app: tauri::AppHandle) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    if let Some(u) = updater.check().await.map_err(|e| e.to_string())? {
        let (a1, a2) = (app.clone(), app.clone());
        let (mut unduh, mut kirim) = (0u64, 0u64);
        u.download_and_install(
            move |chunk, total| {
                unduh += chunk as u64;
                let selesai = total.map_or(false, |t| unduh >= t);
                if unduh - kirim >= 150_000 || selesai {
                    kirim = unduh;
                    let js = format!("progres({},{})", unduh, total.unwrap_or(0));
                    eval(&a1, "panel", js.clone());
                    eval(&a1, "side", js);
                }
            },
            move || {
                eval(&a2, "panel", "progres(-1,0)".to_string());
                eval(&a2, "side", "progres(-1,0)".to_string());
            },
        )
        .await
        .map_err(|e| e.to_string())?;
        app.restart();
    }
    Ok(())
}

// Dipakai saat alamat sebuah AI diedit: arahkan webview yang sudah terbuka ke alamat baru
#[tauri::command]
async fn ganti_url(url: String, akun_id: String, app: tauri::AppHandle) -> Result<(), String> {
    if !aman(&akun_id) {
        return Err("id akun tidak valid".into());
    }
    let parsed = url.parse::<tauri::Url>().map_err(|e| e.to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("hanya alamat http/https yang diizinkan".into());
    }
    if let Some(wv) = app.get_webview(&format!("ai_{}", akun_id)) {
        wv.navigate(parsed).map_err(|e| e.to_string())?;
    }
    Ok(())
}
