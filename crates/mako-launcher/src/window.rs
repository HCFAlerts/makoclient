use mako_launcher_core::process::WindowControl;
use tauri::{AppHandle, Manager};

pub const MAIN_WINDOW: &str = "main";

/// Shows the launcher window, building it again from the config when it was closed while the game ran.
pub fn show_main_window(app: &AppHandle) {
    let window = match app.get_webview_window(MAIN_WINDOW) {
        Some(window) => window,
        None => {
            let Some(config) = app
                .config()
                .app
                .windows
                .iter()
                .find(|window| window.label == MAIN_WINDOW)
            else {
                return;
            };
            match tauri::WebviewWindowBuilder::from_config(app, config)
                .and_then(|builder| builder.build())
            {
                Ok(window) => window,
                Err(error) => {
                    eprintln!("Could not open the launcher window again: {error}");
                    return;
                }
            }
        }
    };
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

pub struct MainWindow(pub AppHandle);

impl WindowControl for MainWindow {
    fn close(&self) {
        if let Some(window) = self.0.get_webview_window(MAIN_WINDOW) {
            // WebKitGTK keeps the web process of a closed window alive (about 200 MB RSS measured) and starts a new one
            // when the window opens again, so end it first.
            #[cfg(target_os = "linux")]
            let _ = window.with_webview(|webview| {
                use webkit2gtk::WebViewExt;
                webview.inner().terminate_web_process();
            });
            let _ = window.destroy();
        }
    }

    fn show(&self) {
        show_main_window(&self.0);
    }
}
