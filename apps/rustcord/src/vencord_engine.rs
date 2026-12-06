//! Experimental in-process web mode. It never starts the native Discord backend.
//! Official Vencord assets are obtained separately; no GPL bundle is checked in.
use eframe::egui;
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use wry::{
    dpi::{PhysicalPosition, PhysicalSize},
    WebView, WebViewBuilder,
};

const SCRIPT_SHA: &str = "8d1fef6de751eb5163875cd307d0a0b40b027177dc4f2160d3167b4d47041757";
const CSS_SHA: &str = "493573ba1090e92383fb84a459939fbfb8ae0ac39f42a2e0532017a41691502b";
const BOOTSTRAP: &str = include_str!("vencord_bootstrap.js");
const HOME: &str = "https://discord.com/app";
static SWITCH: AtomicBool = AtomicBool::new(false);

pub fn request_switch() {
    SWITCH.store(true, Ordering::SeqCst);
}
fn take_switch() -> bool {
    SWITCH.swap(false, Ordering::SeqCst)
}

fn read_asset(path: &Path, max: u64, expected: &str) -> Result<String, String> {
    let metadata = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !metadata.is_file() || metadata.len() > max {
        return Err("Invalid asset size or type".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > max || format!("{:x}", Sha256::digest(&bytes)) != expected {
        return Err(format!("Asset integrity check failed: {}", path.display()));
    }
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

fn assets_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("RUSTCORD_VENCORD_ASSETS") {
        let dir = PathBuf::from(dir);
        if dir.is_absolute() {
            return Ok(dir);
        }
        return Err("RUSTCORD_VENCORD_ASSETS must be an absolute directory".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(exe.with_file_name("vencord-assets"))
}

fn bootstrap() -> Result<String, String> {
    let dir = assets_dir()?;
    let js = read_asset(&dir.join("Vencord.user.js"), 2_000_000, SCRIPT_SHA)?;
    let css = read_asset(&dir.join("browser.css"), 200_000, CSS_SHA)?;
    let css = serde_json::to_string(&css).map_err(|e| e.to_string())?;
    // Replace the markers once. The newline prevents a final sourceURL comment
    // in the upstream bundle from swallowing the closing brace.
    Ok(BOOTSTRAP
        .replacen("__RUSTCORD_VENCORD_CSS__", &css, 1)
        .replacen("__RUSTCORD_VENCORD_SCRIPT__", &format!("{js}\n"), 1))
}
pub fn assets_ready() -> Result<(), String> {
    bootstrap().map(|_| ())
}

fn allowed_navigation(value: &str) -> bool {
    if value == "about:blank" {
        return true;
    }
    url::Url::parse(value).is_ok_and(|u| {
        u.scheme() == "https"
            && u.port().is_none()
            && u.username().is_empty()
            && u.password().is_none()
            && u.host_str().is_some_and(|host| {
                host == "discord.com" || host == "hcaptcha.com" || host.ends_with(".hcaptcha.com")
            })
    })
}
fn bounds(rect: egui::Rect, scale: f32) -> wry::Rect {
    wry::Rect {
        position: PhysicalPosition::new(
            (rect.left() * scale).round() as i32,
            (rect.top() * scale).round() as i32,
        )
        .into(),
        size: PhysicalSize::new(
            (rect.width() * scale).max(1.0).round() as u32,
            (rect.height() * scale).max(1.0).round() as u32,
        )
        .into(),
    }
}

struct WebMode {
    view: Option<WebView>,
    script: Option<String>,
    error: Option<String>,
}

impl eframe::App for WebMode {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(target_os = "linux")]
        crate::linux::pump(ctx, self.view.is_some());

        egui::TopBottomPanel::top("compatibility_controls").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Return to native RustCord").clicked() {
                    // Shut down this webview before restarting the native client.
                    self.view.take();
                    request_switch();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if ui.button("Reload").clicked() {
                    if let Some(view) = &self.view {
                        let _ = view.evaluate_script("location.reload()");
                    }
                }
                ui.label("Vencord web mode • experimental • session-only");
            });
        });
        if SWITCH.load(Ordering::SeqCst) {
            return;
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(error) = &self.error {
                ui.heading("Vencord web mode could not start");
                ui.label(error);
                ui.label("See VENCORD-INTEGRATION.md for the pinned assets and setup.");
                return;
            }
            let rect = ui.available_rect_before_wrap();
            let scale = ctx.pixels_per_point();
            if let Some(view) = &self.view {
                let _ = view.set_bounds(bounds(rect, scale));
            } else if let Some(script) = self.script.take() {
                #[cfg(target_os = "linux")]
                if let Err(error) = crate::linux::web_pages_available() {
                    self.error = Some(error);
                    return;
                }
                let view = WebViewBuilder::new()
                    .with_incognito(true)
                    .with_devtools(false)
                    .with_autoplay(true)
                    .with_background_color((30, 31, 34, 255))
                    .with_initialization_script(script)
                    .with_navigation_handler(|url| allowed_navigation(&url))
                    .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
                    .with_download_started_handler(|_, _| false)
                    .with_url(HOME)
                    .with_bounds(bounds(rect, scale))
                    .build_as_child(frame);
                match view {
                    Ok(view) => self.view = Some(view),
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        });
    }
}

pub fn run() -> eframe::Result<()> {
    #[cfg(target_os = "linux")]
    {
        crate::linux::prefer_x11();
        crate::linux::init();
    }
    let (script, error) = match bootstrap() {
        Ok(script) => (Some(script), None),
        Err(error) => (None, Some(error)),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustCord — Vencord")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "RustCord Vencord",
        options,
        Box::new(move |_| {
            Ok(Box::new(WebMode {
                view: None,
                script,
                error,
            }))
        }),
    );
    if take_switch() {
        restart(false);
    }
    result
}

pub fn restart_if_requested() {
    if take_switch() {
        restart(true);
    }
}
fn restart(web: bool) {
    let result = std::env::current_exe().and_then(|exe| {
        let mut command = std::process::Command::new(exe);
        if web {
            command.arg("--vencord");
        }
        command.spawn()
    });
    if let Err(error) = result {
        eprintln!("Could not switch RustCord engine: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_restricts_origin() {
        for allowed in [
            "https://discord.com/app",
            "https://hcaptcha.com/",
            "https://newassets.hcaptcha.com/x",
            "about:blank",
        ] {
            assert!(allowed_navigation(allowed));
        }
        for denied in [
            "http://discord.com/app",
            "https://discord.com.evil.com/",
            "https://discord.com@evil.com/",
            "https://discord.com:444/",
            "file:///tmp/test",
            "https://evil.com/",
        ] {
            assert!(!allowed_navigation(denied));
        }
    }
    #[test]
    fn asset_verification_fails_closed() {
        let path = std::env::temp_dir().join(format!("rustcord-vc-test-{}", std::process::id()));
        std::fs::write(&path, b"hello").unwrap();
        let hash = format!("{:x}", Sha256::digest(b"hello"));
        assert_eq!(read_asset(&path, 10, &hash).unwrap(), "hello");
        assert!(read_asset(&path, 4, &hash).is_err());
        assert!(read_asset(&path, 10, &"0".repeat(64)).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
