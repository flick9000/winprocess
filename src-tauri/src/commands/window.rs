use tauri::{Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub fn create_main_window<R: Runtime>(app: &impl Manager<R>) -> tauri::Result<WebviewWindow<R>> {
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App(Default::default()))
        .title("WinProcess")
        .inner_size(1200.0, 776.0)
        .min_inner_size(750.0, 650.0)
        .visible(false) // shown by the frontend
        .decorations(false)
        .browser_accelerator_keys(false)
        .center()
        .build()
}

pub fn show_main<R: Runtime>(app: &impl Manager<R>) {
    match app.get_webview_window("main") {
        Some(w) => drop((w.show(), w.unminimize(), w.set_focus())),
        None => drop(create_main_window(app)),
    }
}
