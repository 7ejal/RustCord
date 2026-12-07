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
                let mut response = client
                    .get(format!("https://api.github.com/repos/{owner}/{repository}"))
                    .header("Accept", "application/vnd.github+json")
                    .send()
                    .await
                    .map_err(|_| TaskError::Failed)?;
                if !response.status().is_success() {
                    return Err(TaskError::Failed);
                }
                if response
                    .content_length()
                    .is_some_and(|n| n > MAX_FILE_BYTES as u64)
                {
                    return Err(TaskError::OutputTooLarge);
                }
                let mut bytes = Vec::new();
                while let Some(chunk) = response.chunk().await.map_err(|_| TaskError::Failed)? {
                    if cancel.cancelled() {
                        return Err(TaskError::Cancelled);
                    }
                    if bytes.len() + chunk.len() > MAX_FILE_BYTES {
                        return Err(TaskError::OutputTooLarge);
                    }
                    bytes.extend_from_slice(&chunk);
                }
                String::from_utf8(bytes).map_err(|_| TaskError::Failed)
            })
            .await
            .map_err(|_| TaskError::TimedOut)?
        })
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
