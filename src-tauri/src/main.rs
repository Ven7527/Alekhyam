//! Alekhyam desktop app: a Tauri shell around `alekhyamCore`.
//!
//! The Rust side owns every piece of state (data, document, undo history,
//! settings); the web view in `ui/` is purely a view that renders what it is
//! given and sends edits back through the commands in `commands.rs`.
#![allow(non_snake_case)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
#[cfg(feature = "dev-driver")]
mod devDriver;
mod settings;
mod watcher;

use std::path::PathBuf;
use std::sync::Mutex;

use alekhyamCore::plot::FontBook;
use alekhyamCore::session::Session;
use tauri::{DragDropEvent, Manager, WindowEvent};

use commands::{lock, AppState};
use settings::Settings;

/// The command list, plus the developer driver's commands when enabled.
macro_rules! withCommands {
    ($builder:expr; $($cmd:path),* $(,)?) => {{
        let builder = $builder;
        #[cfg(feature = "dev-driver")]
        let builder = builder.invoke_handler(tauri::generate_handler![$($cmd,)* devDriver::devSnapshot, devDriver::devLog, devDriver::devExit]);
        #[cfg(not(feature = "dev-driver"))]
        let builder = builder.invoke_handler(tauri::generate_handler![$($cmd),*]);
        builder
    }};
}

fn main() {
    // Files given on the command line (or by a file-manager double-click on
    // a .plot) open once the window is ready.
    let startupPaths: Vec<PathBuf> = std::env::args().skip(1).filter(|a| !a.starts_with('-')).map(PathBuf::from).collect();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(move |app| {
            let configDir = app.path().app_config_dir().unwrap_or_else(|_| PathBuf::from("."));
            let settingsPath = configDir.join("settings.json");
            let settings = Settings::load(&settingsPath);
            let handle = app.handle().clone();
            let watcher = watcher::FileWatcher::new(move |paths| commands::onFilesChanged(&handle, paths)).ok();
            app.manage(AppState {
                session: Mutex::new(Session::new(FontBook::system())),
                settings: Mutex::new(settings),
                settingsPath,
                watcher: Mutex::new(watcher),
                #[cfg(not(target_os = "linux"))]
                clipboard: Mutex::new(None),
                startupPaths: Mutex::new(startupPaths.clone()),
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event {
                commands::onFilesDropped(window.app_handle(), paths.clone());
            }
        })
        .on_page_load(|_webview, payload| {
            #[cfg(feature = "dev-driver")]
            if payload.event() == tauri::webview::PageLoadEvent::Finished {
                devDriver::inject(_webview);
            }
            let _ = payload;
        });
    withCommands!(builder;
            commands::bootstrap,
            commands::bundledFonts,
            commands::fontData,
            commands::getState,
            commands::commitDoc,
            commands::undo,
            commands::redo,
            commands::openDataFiles,
            commands::openPaths,
            commands::reloadAll,
            commands::clearFiles,
            commands::addSeries,
            commands::addAllColumns,
            commands::applyPalette,
            commands::addShape,
            commands::duplicateShape,
            commands::moveLayer,
            commands::setActivePanel,
            commands::setLayout,
            commands::addInset,
            commands::splitPanel,
            commands::deletePanel,
            commands::duplicatePanel,
            commands::moveLayerToPanel,
            commands::importImage,
            commands::addComparison,
            commands::addFit,
            commands::runFit,
            commands::checkModel,
            commands::checkFilter,
            commands::previewFormula,
            commands::addComputedColumn,
            commands::columnStats,
            commands::preview,
            commands::render,
            commands::hover,
            commands::setView,
            commands::resetView,
            commands::exportPlot,
            commands::pickExportPath,
            commands::exportData,
            commands::copyPlot,
            commands::saveProject,
            commands::openProject,
            commands::saveTemplate,
            commands::loadTemplate,
            commands::updateSettings,
            commands::clearRecent,
            commands::quitApp,
    )
        .build(tauri::generate_context!())
        .expect("failed to start Alekhyam")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let state = app.state::<AppState>();
                let _ = lock(&state.settings).save(&state.settingsPath);
            }
        });
}
