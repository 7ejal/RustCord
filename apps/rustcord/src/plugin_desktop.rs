//! Reviewed native service implementations. Called only from host-owned
//! confirmation UI; never given Discord credentials or a plugin-selected path.
use rencord::desktop::{ResultValue, MAX_FILE_BYTES};
use rencord::tasks::{TaskError, TaskRequest};
use std::{
    io::{Read, Write},
    net::IpAddr,
    path::Path,
    time::Duration,
};

fn text_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("txt") || s.eq_ignore_ascii_case("json"))
}
pub fn import_text(path: &Path) -> ResultValue {
    if !text_extension(path) {
        return ResultValue::Failed;
    }
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return ResultValue::Failed;
    };
    if !meta.file_type().is_file() || meta.len() > MAX_FILE_BYTES as u64 {
        return ResultValue::Failed;
    }
    let Ok(file) = std::fs::File::open(path) else {
        return ResultValue::Failed;
    };
    if !file
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= MAX_FILE_BYTES as u64)
    {
        return ResultValue::Failed;
    }
    let mut bytes = Vec::new();
    if file
        .take((MAX_FILE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() > MAX_FILE_BYTES
    {
        return ResultValue::Failed;
    }
    if let Ok(text) = String::from_utf8(bytes) {
        ResultValue::Imported(text)
    } else {
        ResultValue::Failed
    }
}
pub fn export_text(path: &Path, text: &str) -> ResultValue {
    if !text_extension(path) || text.len() > MAX_FILE_BYTES {
        return ResultValue::Failed;
    }
    // create_new is atomic: never replace an existing file or symlink.
    let Ok(mut file) = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    else {
        return ResultValue::Failed;
    };
    if file
        .write_all(text.as_bytes())
        .and_then(|_| file.sync_all())
        .is_ok()
    {
        ResultValue::Exported
    } else {
        ResultValue::Failed
    }
}
fn public_ip(ip: IpAddr) -> bool {
    // Restrict to globally routable addresses, with explicit reservations.
    // Deny IPv6 altogether until a reviewed IPv6 policy is added.
    let IpAddr::V4(ip) = ip else {
        return false;
    };
    let [a, b, c, _] = ip.octets();
    !(a == 0
        || a == 10
        || a == 127
        || a >= 224
        || a == 169 && b == 254
        || a == 172 && (16..=31).contains(&b)
        || a == 192 && (b == 168 || b == 0 || b == 2 || b == 88 && c == 99)
        || a == 100 && (64..=127).contains(&b)
        || a == 198 && (b == 18 || b == 19 || b == 51 && c == 100)
        || a == 203 && b == 0 && c == 113)
}
#[derive(serde::Deserialize, serde::Serialize)]
struct RepositoryMetadata {
    full_name: String,
    private: bool,
    description: Option<String>,
    stargazers_count: u64,
    forks_count: u64,
    open_issues_count: u64,
    archived: bool,
}
fn parse_repository(bytes: &[u8], owner: &str, repository: &str) -> Result<String, TaskError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(TaskError::OutputTooLarge);
    }
    let mut data: RepositoryMetadata =
        serde_json::from_slice(bytes).map_err(|_| TaskError::Failed)?;
    if data.private
        || !data
            .full_name
            .eq_ignore_ascii_case(&format!("{owner}/{repository}"))
    {
        return Err(TaskError::Failed);
    }
    if let Some(description) = data.description.as_mut() {
        if description.len() > 1024 {
            return Err(TaskError::OutputTooLarge);
        }
        description.retain(|c| !c.is_control());
    }
    serde_json::to_string(&data).map_err(|_| TaskError::Failed)
}
async fn repository_response(
    mut response: reqwest::Response,
    cancelled: impl Fn() -> bool,
    owner: &str,
    repository: &str,
) -> Result<String, TaskError> {
    if response.status() != reqwest::StatusCode::OK {
        return Err(TaskError::Failed);
    }
    if !response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|h| h.to_str().ok())
        .is_some_and(|h| {
            matches!(
                h.split(';').next().unwrap_or("").trim(),
                "application/json" | "application/vnd.github+json"
            )
        })
    {
        return Err(TaskError::Failed);
    }
    if response
        .content_length()
        .is_some_and(|n| n > MAX_FILE_BYTES as u64)
    {
        return Err(TaskError::OutputTooLarge);
    }
    let mut bytes = Vec::new();
    loop {
        if cancelled() {
            return Err(TaskError::Cancelled);
        }
        let Some(chunk) = response.chunk().await.map_err(|_| TaskError::Failed)? else {
            break;
        };
        if bytes.len().saturating_add(chunk.len()) > MAX_FILE_BYTES {
            return Err(TaskError::OutputTooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    if cancelled() {
        return Err(TaskError::Cancelled);
    }
    parse_repository(&bytes, owner, repository)
}
pub fn github_job(tag: &'static str, owner: String, repository: String) -> TaskRequest {
    TaskRequest::new(tag, Duration::from_secs(12), move |cancel| {
        if cancel.cancelled() {
            return Err(TaskError::Cancelled);
        }
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| TaskError::Failed)?;
        rt.block_on(async {
            tokio::time::timeout(Duration::from_secs(10), async {
                // Resolve and pin an explicitly approved public host; disable
                // proxies, redirects and ambient credentials. Fail closed.
                let addrs: Vec<_> = tokio::net::lookup_host(("api.github.com", 443))
                    .await
                    .map_err(|_| TaskError::Failed)?
                    .collect();
                if addrs.is_empty() || addrs.len() > 16 || addrs.iter().any(|a| !public_ip(a.ip()))
                {
                    return Err(TaskError::Failed);
                }
                let client = reqwest::Client::builder()
                    .no_proxy()
                    .redirect(reqwest::redirect::Policy::none())
                    .resolve_to_addrs("api.github.com", &addrs)
                    .timeout(Duration::from_secs(8))
                    .user_agent("RustCord-Native-SDK")
                    .build()
                    .map_err(|_| TaskError::Failed)?;
                if cancel.cancelled() {
                    return Err(TaskError::Cancelled);
                }
                let response = client
                    .get(format!("https://api.github.com/repos/{owner}/{repository}"))
                    .header("Accept", "application/vnd.github+json")
                    .send()
                    .await
                    .map_err(|_| TaskError::Failed)?;
                repository_response(response, || cancel.cancelled(), &owner, &repository).await
            })
            .await
            .map_err(|_| TaskError::TimedOut)?
        })
    })
}
/// The platform receives only explicitly confirmed ordinary text. No custom
/// sender identity, arbitrary actions, icon files, URLs or audio are accepted.
pub fn notification_job(
    tag: &'static str,
    plugin: String,
    text: String,
    allowed: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> TaskRequest {
    TaskRequest::new(tag, Duration::from_secs(8), move |cancel| {
        if cancel.cancelled() || !allowed.load(std::sync::atomic::Ordering::Acquire) {
            return Err(TaskError::Cancelled);
        }
        let title = format!(
            "RustCord · Local plugin · {}",
            plugin.chars().take(64).collect::<String>()
        );
        #[cfg(windows)]
        let result = crate::tray::try_notify(&title, &text)
            .then_some(())
            .ok_or(TaskError::Failed);
        #[cfg(target_os = "linux")]
        let result = (|| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|_| TaskError::Failed)?;
            // Notification servers may render markup; send only literal text.
            let body = text
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            runtime.block_on(async {
                let mut notification = notify_rust::Notification::new();
                notification
                    .appname("RustCord")
                    .summary(&title)
                    .body(&body)
                    .hint(notify_rust::Hint::SuppressSound(true))
                    .timeout(5000);
                tokio::time::timeout(Duration::from_secs(5), notification.show_async())
                    .await
                    .map_err(|_| TaskError::TimedOut)?
                    .map(|_| ())
                    .map_err(|_| TaskError::Failed)
            })
        })();
        #[cfg(target_os = "macos")]
        let result = (|| {
            // Never fall back to pretending to be another installed app.
            notify_rust::set_application("dev.RustCord.RustCord").map_err(|_| TaskError::Failed)?;
            notify_rust::Notification::new()
                .summary(&title)
                .body(&text)
                .show()
                .map(|_| ())
                .map_err(|_| TaskError::Failed)
        })();
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        let result: Result<(), TaskError> = Err(TaskError::Failed);
        result?;
        if cancel.cancelled() {
            return Err(TaskError::Cancelled);
        }
        // Acceptance by the backend is not proof the OS displayed it.
        Ok("Notification request accepted by platform backend".into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_addresses_are_rejected() {
        for ip in [
            "127.0.0.1",
            "169.254.169.254",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.1.1",
            "100.64.0.1",
            "192.0.2.1",
            "198.51.100.1",
            "203.0.113.1",
            "::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(!public_ip(ip.parse().unwrap()), "{ip}");
        }
        assert!(public_ip("8.8.8.8".parse().unwrap()));
    }
    #[test]
    fn bounded_file_import_and_no_overwrite() {
        let path = std::env::temp_dir().join(format!(
            "rustcord-sdk-file-{}-{}.txt",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert_eq!(export_text(&path, "test"), ResultValue::Exported);
        assert_eq!(export_text(&path, "replacement"), ResultValue::Failed);
        assert_eq!(import_text(&path), ResultValue::Imported("test".into()));
        std::fs::write(&path, vec![b'x'; MAX_FILE_BYTES + 1]).unwrap();
        assert_eq!(import_text(&path), ResultValue::Failed);
        std::fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
mod provider_tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    const VALID: &str = r#"{"full_name":"Owner/Repo","private":false,"description":"Synthetic","stargazers_count":1,"forks_count":2,"open_issues_count":3,"archived":false,"unused_secret":"not forwarded"}"#;
    #[test]
    fn repository_parser_rejects_private_mismatched_and_malformed_metadata() {
        let parsed = parse_repository(VALID.as_bytes(), "owner", "repo").unwrap();
        assert!(!parsed.contains("unused_secret"));
        assert!(parse_repository(VALID.as_bytes(), "other", "repo").is_err());
        assert!(
            parse_repository(VALID.replace("false", "true").as_bytes(), "owner", "repo").is_err()
        );
        assert!(parse_repository(b"{", "owner", "repo").is_err());
        assert_eq!(
            parse_repository(&vec![b'x'; MAX_FILE_BYTES + 1], "owner", "repo"),
            Err(TaskError::OutputTooLarge)
        );
    }
    async fn mock_response(status: &str, body: Vec<u8>, delay: Duration) -> reqwest::Response {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let status = status.to_owned();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 2048];
            let _ = stream.read(&mut request).await;
            let header=format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len());
            if stream.write_all(header.as_bytes()).await.is_ok() {
                tokio::time::sleep(delay).await;
                let _ = stream.write_all(&body).await;
            }
        });
        reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap()
            .get(format!("http://{addr}/fixture"))
            .send()
            .await
            .unwrap()
    }
    #[tokio::test]
    async fn bounded_mock_response_success_error_and_cancellation() {
        let response = mock_response("200 OK", VALID.as_bytes().to_vec(), Duration::ZERO).await;
        assert!(repository_response(response, || false, "owner", "repo")
            .await
            .is_ok());
        let response = mock_response("302 Found", VALID.as_bytes().to_vec(), Duration::ZERO).await;
        assert_eq!(
            repository_response(response, || false, "owner", "repo").await,
            Err(TaskError::Failed)
        );
        let response =
            mock_response("200 OK", vec![b'x'; MAX_FILE_BYTES + 1], Duration::ZERO).await;
        assert_eq!(
            repository_response(response, || false, "owner", "repo").await,
            Err(TaskError::OutputTooLarge)
        );
        let response = mock_response("200 OK", b"broken".to_vec(), Duration::ZERO).await;
        assert_eq!(
            repository_response(response, || false, "owner", "repo").await,
            Err(TaskError::Failed)
        );
        let response = mock_response("200 OK", VALID.as_bytes().to_vec(), Duration::ZERO).await;
        assert_eq!(
            repository_response(response, || true, "owner", "repo").await,
            Err(TaskError::Cancelled)
        );
    }
    #[tokio::test]
    async fn slow_mock_body_obeys_deadline() {
        let response = mock_response(
            "200 OK",
            VALID.as_bytes().to_vec(),
            Duration::from_millis(100),
        )
        .await;
        assert!(tokio::time::timeout(
            Duration::from_millis(20),
            repository_response(response, || false, "owner", "repo")
        )
        .await
        .is_err());
    }
}
