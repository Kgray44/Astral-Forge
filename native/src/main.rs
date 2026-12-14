#![windows_subsystem = "windows"]
use astral_forge::{
    runtime::{Engine, Snapshot},
    store::{History, Request},
};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, RunEvent, WebviewWindowBuilder,
};

#[tauri::command]
fn snapshot(
    engine: tauri::State<'_, Engine>,
    window: tauri::WebviewWindow,
) -> Result<Snapshot, &'static str> {
    // CI-only transport outage. The native sampler keeps measuring normally.
    #[cfg(feature = "smoke")]
    if matches!(window.title().as_deref(), Ok("AF test stale")) {
        return Err("Snapshot unavailable");
    }
    let mut result = engine.snapshot();
    result.minimized =
        window.is_minimized().unwrap_or(true) || !window.is_visible().unwrap_or(false);
    Ok(result)
}
#[tauri::command]
async fn history(app: AppHandle, id: String, start: u64, end: u64) -> Result<History, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Engine>().history(Request { id, start, end })
    })
    .await
    .map_err(|_| "History offline")?
}
fn show(app: &AppHandle) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window("main") {
        w.show()?;
        w.unminimize()?;
        w.set_focus()
    } else {
        let builder = WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?;
        #[cfg(feature = "smoke")]
        let builder = builder
            .initialization_script(if std::env::args().any(|a| a == "--cost-ui") {
                include_str!("../../probe/hosted_cost.js")
            } else {
                include_str!("../../probe/smoke.js")
            })
            .on_document_title_changed(|window, title| {
                if title.starts_with("AF test ") && title.len() < 64 {
                    let _ = window.set_title(&title);
                }
            });
        let window = builder.build()?;
        let view = window.clone();
        window.on_window_event(move |event| {
            if matches!(
                event,
                tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(_)
            ) {
                let hidden = matches!(event, tauri::WindowEvent::Focused(false))
                    || view.is_minimized().unwrap_or(true)
                    || !view.is_visible().unwrap_or(false);
                let _ = view.eval(if hidden {
                    "window.dispatchEvent(new Event('forge-suspend'))"
                } else {
                    "window.dispatchEvent(new Event('forge-restore'))"
                });
            }
        });
        Ok(())
    }
}
fn reopen(app: &AppHandle, diagnostics: bool) {
    // Creating a WebView2 from a synchronous Windows event can deadlock.
    let handle = app.clone();
    std::thread::spawn(move || {
        if show(&handle).is_ok() && diagnostics {
            if let Some(w) = handle.get_webview_window("main") {
                let _ = w.eval(
                    "location.hash='diagnostics';window.dispatchEvent(new Event('hashchange'))",
                );
            }
        }
    });
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            reopen(app, false);
        }))
        .invoke_handler(tauri::generate_handler![snapshot, history])
        .setup(|app| {
            let path = app.path().app_local_data_dir()?.join("sentinel.sqlite");
            app.manage(Engine::start(path));
            let item =
                |id: &str, label: &str| MenuItem::with_id(app, id, label, true, None::<&str>);
            let open = item("show", "Open observatory")?;
            let toggle = item("toggle", "Pause Sentinel")?;
            let status = item("status", "Inspect collector status")?;
            let clear = item("clear", "Delete local history (pause first)")?;
            clear.set_enabled(false)?;
            let exit = item("exit", "Exit Astral Forge")?;
            let menu = Menu::with_items(app, &[&open, &status, &toggle, &clear, &exit])?;
            let confirm = AtomicBool::new(false);
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Astral Forge · Sentinel")
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(move |app, event| {
                    let engine = app.state::<Engine>();
                    let paused = engine.snapshot().paused;
                    if event.id.as_ref() != "clear" {
                        confirm.store(false, Ordering::Relaxed);
                        let _ = clear.set_text("Delete local history (pause first)");
                    }
                    match event.id.as_ref() {
                        "show" => reopen(app, false),
                        "status" => reopen(app, true),
                        "toggle" => {
                            engine.pause(!paused);
                            let _ = toggle.set_text(if paused {
                                "Pause Sentinel"
                            } else {
                                "Resume Sentinel"
                            });
                            let _ = clear.set_enabled(!paused);
                        }
                        "clear" if paused => {
                            let label = if !confirm.swap(true, Ordering::Relaxed) {
                                "Confirm permanent deletion"
                            } else {
                                confirm.store(false, Ordering::Relaxed);
                                if engine.erase_paused() {
                                    "Deletion requested · inspect status"
                                } else {
                                    "Busy · retry deletion"
                                }
                            };
                            let _ = clear.set_text(label);
                        }
                        "exit" => app.exit(0),
                        _ => {}
                    }
                })
                .build(app)?;
            if !std::env::args().any(|s| s == "--background") {
                show(app.handle())?;
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Astral Forge startup failed")
        .run(|app, event| match event {
            RunEvent::ExitRequested {
                code: None, api, ..
            } => api.prevent_exit(),
            RunEvent::Exit => app.state::<Engine>().shutdown(),
            _ => {}
        });
}
