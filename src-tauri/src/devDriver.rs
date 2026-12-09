//! Developer driver (feature `dev-driver`): lets a JS script steer the real
//! window and capture it, for checking the UI where no screenshot tool or
//! virtual display is available.
//!
//!     ALEKHYAM_DRIVE=script.js cargo run -p alekhyam --features dev-driver -- data.csv
//!
//! The script runs once the page has loaded and can call the commands
//! `devSnapshot(path)`, `devLog(message)` and `devExit(code)` via
//! `__TAURI__.core.invoke`. The window tests in `src-tauri/tests/window`
//! are built on these.

use tauri::{AppHandle, Manager};

#[tauri::command]
pub fn devLog(message: String) {
    eprintln!("[drive] {message}");
}

/// End the app with an exit status, so a driver script can report failure.
#[tauri::command]
pub fn devExit(app: AppHandle, code: i32) {
    app.exit(code);
}

#[tauri::command]
pub async fn devSnapshot(app: AppHandle, path: String) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("no window")?;
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    window
        .with_webview(move |wv| {
            use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};
            let view = wv.inner();
            view.snapshot(SnapshotRegion::Visible, SnapshotOptions::NONE, None::<&gio::Cancellable>, move |res| {
                let out = res.map_err(|e| e.to_string()).and_then(|surface| {
                    let mut file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
                    let image = cairo::ImageSurface::try_from(surface).map_err(|_| "not an image surface".to_string())?;
                    image.write_to_png(&mut file).map_err(|e| e.to_string())
                });
                let _ = tx.send(out);
            });
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(10)).map_err(|e| e.to_string())?
}

/// Inject the driver script named by ALEKHYAM_DRIVE, if any.
pub fn inject(window: &tauri::Webview) {
    if let Ok(path) = std::env::var("ALEKHYAM_DRIVE") {
        match std::fs::read_to_string(&path) {
            Ok(js) => {
                let _ = window.eval(&js);
            }
            Err(e) => eprintln!("[drive] cannot read {path}: {e}"),
        }
    }
}

use webkit2gtk::gio;
