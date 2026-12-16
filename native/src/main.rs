#![windows_subsystem = "windows"]
mod graphics_import;
use astral_forge::{
    directory::{Directory, Source},
    fusion::{Subscription, Update},
    observation::Selection,
    runtime::{Engine, Snapshot},
    store::{History, Request},
};
use astral_sentinel::v1::{Batch, Envelope, Fault};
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
#[tauri::command]
fn explorer_manifest(dir: tauri::State<'_, Directory>) -> Result<Vec<Source>, Fault> {
    dir.manifest()
}

#[tauri::command]
async fn explorer_catalog(
    app: AppHandle,
    provider: String,
    revision: u64,
) -> Result<tauri::ipc::Response, Fault> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Directory>()
            .catalog(&provider, revision)
            .map(tauri::ipc::Response::new)
    })
    .await
    .map_err(|_| Fault::Failed)?
}

#[tauri::command]
fn explorer_live(
    dir: tauri::State<'_, Directory>,
    provider: String,
    revision: u64,
    id: String,
) -> Result<Option<Envelope<Batch>>, Fault> {
    dir.latest(&provider, revision, &id)
}

#[cfg(feature = "smoke")]
#[tauri::command]
async fn smoke_directory(app: AppHandle, size: usize) -> Result<(), Fault> {
    if std::env::var_os("AF_DIRECTORY_OUTPUT").is_none() {
        return Err(Fault::Denied);
    }
    tauri::async_runtime::spawn_blocking(move || {
        astral_forge::directory::fixture::populate(&app.state::<Directory>(), size)
    })
    .await
    .map_err(|_| Fault::Failed)?
}

#[cfg(feature = "smoke")]
#[tauri::command]
fn smoke_result(values: std::collections::BTreeMap<String, u64>) -> Result<(), Fault> {
    let path =
        std::path::PathBuf::from(std::env::var_os("AF_DIRECTORY_OUTPUT").ok_or(Fault::Denied)?);
    let size = values.get("size").copied().ok_or(Fault::Invalid)?;
    if !matches!(size, 20000 | 32768 | 65536 | 100000)
        || values.len() > 48
        || values.keys().any(|k| k.len() > 48)
    {
        return Err(Fault::Invalid);
    }
    std::fs::write(
        path.join(format!("directory-{size}.json")),
        serde_json::to_vec(&values).map_err(|_| Fault::Invalid)?,
    )
    .map_err(|_| Fault::Failed)
}

// Only the separate hosted capture journey can export the woodland canvas.
// No arbitrary destinations, overwrites, host screenshots or production IPC.
#[cfg(feature = "smoke")]
#[tauri::command]
fn smoke_woodland(frame: u8, jpeg: String) -> Result<(), Fault> {
    use std::io::Write;
    let folder = std::env::var_os("AF_EMBERWILD_REVIEW").ok_or(Fault::Denied)?;
    if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true")
        || std::env::var("ASTRAL_RUNNER_KIND").as_deref() != Ok("github-hosted")
        || frame > 3
        || !(8_192..=4_194_304).contains(&jpeg.len())
        || !jpeg.starts_with("/9j/")
        || !jpeg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
    {
        return Err(Fault::Invalid);
    }
    std::fs::File::create_new(std::path::PathBuf::from(folder).join(format!("scene-{frame}.b64")))
        .and_then(|mut file| file.write_all(jpeg.as_bytes()))
        .map_err(|_| Fault::Failed)
}

#[tauri::command]
async fn etw_once(
    app: AppHandle,
    window: tauri::WebviewWindow,
    profile: astral_etw::Profile,
    route: Option<astral_etw::diagnostic::ApprovalRoute>,
) -> Result<astral_forge::runtime::TraceAttempt, Fault> {
    if window.label() != "main"
        || !window.is_visible().unwrap_or(false)
        || window.is_minimized().unwrap_or(true)
        || !window.is_focused().unwrap_or(false)
        || cfg!(feature = "smoke")
    {
        return Err(Fault::Denied);
    }
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Engine>()
            .trace_with_route(profile, route.unwrap_or_default())
    })
    .await
    .map_err(|_| Fault::Failed)?
}

#[tauri::command]
fn etw_stop(engine: tauri::State<'_, Engine>) {
    engine.stop_trace();
}

#[tauri::command]
fn observation(engine: tauri::State<'_, Engine>, selection: Selection) -> Result<(), Fault> {
    engine.select(selection)
}
#[tauri::command]
async fn sample_once(
    app: AppHandle,
    source: astral_forge::observation::Source,
) -> Result<usize, Fault> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Engine>().sample_once(source))
        .await
        .map_err(|_| Fault::Failed)?
}
#[tauri::command]
async fn telemetry(
    app: AppHandle,
    run: String,
    after: u64,
    known: std::collections::BTreeMap<String, u64>,
) -> Result<Envelope<Update>, Fault> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Engine>()
            .subscribe(Subscription { run, after, known })
    })
    .await
    .map_err(|_| Fault::Failed)?
}
#[tauri::command]
async fn echo_series(
    app: AppHandle,
    provider: String,
    id: String,
    start: u64,
    end: u64,
) -> Result<astral_echo::store::SeriesPage, Fault> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Engine>().series(provider, id, start, end)
    })
    .await
    .map_err(|_| Fault::Failed)?
}
fn show(app: &AppHandle) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window("main") {
        w.show()?;
        w.unminimize()?;
        w.set_focus()
    } else {
        let builder = WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?;
        #[cfg(feature = "smoke")]
        let hosted_disk = std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true")
            && std::env::var("ASTRAL_RUNNER_KIND").as_deref() == Ok("github-hosted")
            && std::env::var_os("AF_SMOKE_MEMORY").is_none()
            && std::env::var_os("AF_DIRECTORY_OUTPUT").is_none()
            && std::env::var_os("AF_COST_OUTPUT").is_none();
        #[cfg(feature = "smoke")]
        let restart = hosted_disk && std::env::var("AF_HOSTED_RESTART").as_deref() == Ok("1");
        #[cfg(feature = "smoke")]
        let scene = hosted_disk
            && std::env::var_os("AF_HOSTED_RESTART").is_none()
            && std::env::var("AF_HOSTED_SCENE").as_deref() == Ok("1");
        #[cfg(feature = "smoke")]
        let builder = builder
            .initialization_script(if std::env::var_os("AF_DIRECTORY_OUTPUT").is_some() {
                include_str!("../../probe/directory_smoke.js")
            } else if std::env::var_os("AF_EMBERWILD_OUTPUT").is_some() {
                include_str!("../../probe/emberwild_hosted.js")
            } else if std::env::var_os("AF_EMBERWILD_REVIEW").is_some() {
                include_str!("../../probe/emberwild_native_review.js")
            } else if std::env::var_os("AF_COST_OUTPUT").is_some() {
                include_str!("../../probe/hosted_cost.js")
            } else if scene {
                // Measure the public UI with real IPC, without the smoke driver.
                ""
            } else if restart {
                concat!(
                    "window.__AF_DISK_RESTART__ = true;\n",
                    include_str!("../../probe/smoke.js")
                )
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
                tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
            ) || (matches!(event, tauri::WindowEvent::Resized(_))
                && view.is_minimized().unwrap_or(true))
            {
                view.state::<Engine>().stop_trace();
            }
            // Hosted disk supervisors close their own HWND. Use the same
            // normal shutdown as tray Exit. native_ci tests the menu separately.
            #[cfg(feature = "smoke")]
            if (restart || scene) && matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                view.app_handle().exit(0);
            }
            if matches!(
                event,
                tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(_)
            ) {
                let hidden =
                    view.is_minimized().unwrap_or(true) || !view.is_visible().unwrap_or(false);
                let _ = view.eval(if hidden {
                    "window.dispatchEvent(new Event('forge-suspend'))"
                } else if matches!(event, tauri::WindowEvent::Focused(false))
                    || (matches!(event, tauri::WindowEvent::Resized(_))
                        && !view.is_focused().unwrap_or(false))
                {
                    "window.dispatchEvent(new Event('forge-blur'))"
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
// A hosted disk supervisor must never inherit another journey's driver or
// shutdown path. Check presence before creating Tauri, a store or a session.
#[cfg(any(feature = "smoke", test))]
fn ambiguous_driver(present: impl Fn(&str) -> bool) -> bool {
    let disk = present("AF_HOSTED_SCENE") || present("AF_HOSTED_RESTART");
    (disk && present("AF_SMOKE_MEMORY"))
        || [
            "AF_DIRECTORY_OUTPUT",
            "AF_COST_OUTPUT",
            "AF_EMBERWILD_OUTPUT",
            "AF_EMBERWILD_REVIEW",
            "AF_HOSTED_SCENE",
            "AF_HOSTED_RESTART",
        ]
        .iter()
        .filter(|name| present(name))
        .nth(1)
        .is_some()
}

#[test]
fn hosted_disk_never_combines_with_another_driver() {
    for disk in ["AF_HOSTED_SCENE", "AF_HOSTED_RESTART"] {
        assert!(!ambiguous_driver(|name| name == disk));
        for other in [
            "AF_DIRECTORY_OUTPUT",
            "AF_COST_OUTPUT",
            "AF_EMBERWILD_OUTPUT",
            "AF_EMBERWILD_REVIEW",
            "AF_SMOKE_MEMORY",
        ] {
            assert!(ambiguous_driver(|name| name == disk || name == other));
        }
    }
    assert!(ambiguous_driver(|name| name.starts_with("AF_HOSTED_")));
    let review = ["AF_EMBERWILD_REVIEW", "AF_SMOKE_MEMORY"];
    assert!(!ambiguous_driver(|name| review.contains(&name)));
    assert!(!ambiguous_driver(|_| false));
}

fn main() {
    // No Tauri, plugins, database or background collector in either child.
    if let Some(code) =
        astral_etw::diagnostic::worker_exit(&std::env::args().skip(1).collect::<Vec<_>>())
    {
        std::process::exit(i32::from(code));
    }
    #[cfg(feature = "smoke")]
    if ambiguous_driver(|name| std::env::var_os(name).is_some()) {
        eprintln!("Conflicting smoke drivers");
        std::process::exit(2);
    }
    let builder = tauri::Builder::default().manage(Directory::default());
    #[cfg(feature = "smoke")]
    let builder = builder.invoke_handler(tauri::generate_handler![
        snapshot,
        history,
        telemetry,
        sample_once,
        etw_once,
        etw_stop,
        echo_series,
        observation,
        graphics_import::open_graphics_sequence,
        explorer_manifest,
        explorer_catalog,
        explorer_live,
        smoke_directory,
        smoke_result,
        smoke_woodland
    ]);
    #[cfg(not(feature = "smoke"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        snapshot,
        history,
        telemetry,
        sample_once,
        etw_once,
        etw_stop,
        echo_series,
        observation,
        graphics_import::open_graphics_sequence,
        explorer_manifest,
        explorer_catalog,
        explorer_live
    ]);
    builder
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            reopen(app, false);
        }))
        .setup(|app| {
            let path = app.path().app_local_data_dir()?.join("sentinel.sqlite");
            app.manage(Engine::with_selection(
                path,
                app.state::<Directory>().inner().clone(),
                Selection::startup(std::env::args_os().skip(1)),
            ));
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
