//! Experimental in-process web mode. It never starts the native Discord backend.
//! Official Vencord assets are obtained separately; no GPL bundle is checked in.
use eframe::egui;
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    time::Duration,
};
use wry::{
    WebContext, WebView, WebViewBuilder,
    dpi::{PhysicalPosition, PhysicalSize},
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

fn private_dir() -> Result<PathBuf, String> {
    directories::ProjectDirs::from("dev", "RustCord", "RustCord")
        .map(|d| d.config_dir().join("vencord-web"))
        .ok_or_else(|| "Cannot locate RustCord's user configuration folder".into())
}
fn adjacent_assets() -> Result<PathBuf, String> {
    std::env::current_exe()
        .map(|exe| exe.with_file_name("vencord-assets"))
        .map_err(|e| e.to_string())
}
fn explicit_assets() -> Result<Option<PathBuf>, String> {
    if let Some(dir) = std::env::var_os("RUSTCORD_VENCORD_ASSETS") {
        let dir = PathBuf::from(dir);
        if !dir.is_absolute() {
            return Err("RUSTCORD_VENCORD_ASSETS must be an absolute directory".into());
        }
        return Ok(Some(dir));
    }
    Ok(None)
}
fn bootstrap_from(dir: &Path) -> Result<String, String> {
    let js = read_asset(&dir.join("Vencord.user.js"), 2_000_000, SCRIPT_SHA)?;
    let css = read_asset(&dir.join("browser.css"), 200_000, CSS_SHA)?;
    let css = serde_json::to_string(&css).map_err(|e| e.to_string())?;
    Ok(BOOTSTRAP
        .replacen("__RUSTCORD_VENCORD_CSS__", &css, 1)
        .replacen("__RUSTCORD_VENCORD_SCRIPT__", &format!("{js}\n"), 1))
}
async fn fetch_asset(
    client: &reqwest::Client,
    dir: &Path,
    name: &str,
    id: u64,
    limit: usize,
    sha: &str,
) -> Result<(), String> {
    let path = dir.join(name);
    if read_asset(&path, limit as u64, sha).is_ok() {
        return Ok(());
    }
    let url = format!("https://api.github.com/repos/Vencord/Vencord/releases/assets/{id}");
    let mut response = client
        .get(url)
        .header("Accept", "application/octet-stream")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    if response.content_length().is_some_and(|n| n > limit as u64) {
        return Err("Vencord asset exceeds size limit".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if chunk.len() > limit.saturating_sub(bytes.len()) {
            return Err("Vencord asset exceeds size limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    if format!("{:x}", Sha256::digest(&bytes)) != sha {
        return Err(format!("Official Vencord asset checksum mismatch: {name}"));
    }
    std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("Could not install {name}: {e}"))?;
    read_asset(&path, limit as u64, sha).map(|_| ())
}
fn prepare_assets() -> Result<String, String> {
    if let Some(dir) = explicit_assets()? {
        return bootstrap_from(&dir);
    }
    if let Ok(script) = adjacent_assets().and_then(|dir| bootstrap_from(&dir)) {
        return Ok(script);
    }
    let dir = private_dir()?.join("assets-v1");
    if let Ok(script) = bootstrap_from(&dir) {
        return Ok(script);
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let client = reqwest::Client::builder()
            .user_agent("RustCord Vencord Setup")
            .timeout(Duration::from_secs(45))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|e| e.to_string())?;
        fetch_asset(
            &client,
            &dir,
            "Vencord.user.js",
            838533868,
            2_000_000,
            SCRIPT_SHA,
        )
        .await?;
        fetch_asset(&client, &dir, "browser.css", 838533903, 200_000, CSS_SHA).await?;
        bootstrap_from(&dir)
    })
}
fn begin_setup(ctx: egui::Context) -> Receiver<Result<String, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(prepare_assets());
        ctx.request_repaint();
    });
    rx
}

const OPEN_PLUGINS: &str = r#"(() => {
    if (location.origin !== 'https://discord.com') return;
    const c = window.Vencord?.Components;
    if (typeof c?.openSettingsTabModal === 'function' && c.PluginsTab) {
        c.openSettingsTabModal(c.PluginsTab);
    } else {
        alert('Vencord is not ready. Sign in and allow Discord to finish loading, then try Plugins again.');
    }
})()"#;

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
    profile: Option<Box<WebContext>>,
    setup: Option<Receiver<Result<String, String>>>,
    script: Option<String>,
    error: Option<String>,
}

impl eframe::App for WebMode {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(target_os = "linux")]
        crate::linux::pump(ctx, self.view.is_some());

        if let Some(rx) = &self.setup {
            match rx.try_recv() {
                Ok(Ok(script)) => {
                    self.script = Some(script);
                    self.setup = None;
                }
                Ok(Err(error)) => {
                    self.error = Some(error);
                    self.setup = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.error = Some("Vencord setup stopped unexpectedly".into());
                    self.setup = None;
                }
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(150)),
            }
        }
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
                if ui
                    .add_enabled(self.view.is_some(), egui::Button::new("Vencord Plugins"))
                    .clicked()
                {
                    if let Some(view) = &self.view {
                        let _ = view.evaluate_script(OPEN_PLUGINS);
                    }
                }
                ui.label("Vencord web mode • experimental");
            });
        });
        if SWITCH.load(Ordering::SeqCst) {
            return;
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.setup.is_some() {
                ui.spinner();
                ui.heading("Preparing Vencord");
                ui.label("Downloading and verifying official plugin assets if needed…");
                return;
            }
            if let Some(error) = &self.error {
                ui.heading("Vencord web mode could not start");
                ui.label(error);
                if ui.button("Retry setup").clicked() {
                    self.error = None;
                    self.setup = Some(begin_setup(ctx.clone()));
                }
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
                let profile_dir = match private_dir() {
                    Ok(dir) => dir.join("browser-profile"),
                    Err(error) => {
                        self.error = Some(error);
                        return;
                    }
                };
                if let Err(error) = std::fs::create_dir_all(&profile_dir) {
                    self.error = Some(error.to_string());
                    return;
                }
                let mut profile = Box::new(WebContext::new(Some(profile_dir)));
                let view = WebViewBuilder::new_with_web_context(&mut profile)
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
                    Ok(view) => {
                        self.view = Some(view);
                        self.profile = Some(profile);
                    }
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
    crate::cache::make_folders_private();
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
        Box::new(move |cc| {
            Ok(Box::new(WebMode {
                view: None,
                profile: None,
                setup: Some(begin_setup(cc.egui_ctx.clone())),
                script: None,
                error: None,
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
