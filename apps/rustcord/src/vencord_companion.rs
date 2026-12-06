//! Optional handoff to an independently installed Vencord-compatible application.
//! No Vencord code or Discord credentials are passed to the companion.
use std::{
    env,
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    process::{Child, Command},
};

#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    Native,
    Companion(Option<PathBuf>),
}
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Request, &'static str> {
    let mut args = args.into_iter();
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--vencord")) {
        return Ok(Request::Native);
    }
    let path = args.next().map(PathBuf::from);
    if args.next().is_some() {
        return Err("Usage: rustcord --vencord [absolute path to independently installed Vesktop]");
    }
    Ok(Request::Companion(path))
}

fn candidates() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    #[cfg(windows)]
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        paths.push(local.join("Programs").join("Vesktop").join("Vesktop.exe"));
        paths.push(local.join("Vesktop").join("Vesktop.exe"));
    }
    #[cfg(target_os = "macos")]
    {
        paths.push(PathBuf::from("/Applications/Vesktop.app"));
        if let Some(home) = env::var_os("HOME") {
            paths.push(PathBuf::from(home).join("Applications/Vesktop.app"));
        }
    }
    #[cfg(target_os = "linux")]
    {
        paths.push(PathBuf::from("/usr/bin/vesktop"));
        paths.push(PathBuf::from("/usr/local/bin/vesktop"));
        paths.push(PathBuf::from("/opt/Vesktop/vesktop"));
        paths.push(PathBuf::from("/opt/vesktop/vesktop"));
    }
    paths
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
pub fn validate(path: &Path) -> io::Result<PathBuf> {
    if !path.is_absolute() {
        return Err(invalid("Select an absolute executable path."));
    }
    #[cfg(target_os = "macos")]
    let path = {
        let mut path = path.to_path_buf();
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("app"))
        {
            let bin = path.join("Contents/MacOS");
            path = [bin.join("Vesktop"), bin.join("vesktop")]
                .into_iter()
                .find(|p| p.is_file())
                .ok_or_else(|| invalid("This app bundle does not contain Vesktop."))?;
        }
        path
    };
    let path = path.canonicalize()?;
    let meta = path.metadata()?;
    if !meta.is_file() {
        return Err(invalid("Select an executable file."));
    }
    #[cfg(windows)]
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Err(invalid("Select a Windows .exe file."));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 == 0 {
            return Err(invalid("The selected file is not executable."));
        }
    }
    if path == env::current_exe()?.canonicalize()? {
        return Err(invalid("Cannot launch RustCord as its own companion."));
    }
    Ok(path)
}
pub fn discover() -> Option<PathBuf> {
    candidates().iter().find_map(|p| validate(p).ok())
}
pub fn launch(path: Option<&Path>) -> io::Result<Child> {
    let path = match path {
        Some(path) => validate(path)?,
        None => discover().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound,
            "Vesktop is not installed in a known location. Install it separately or select its executable."))?,
    };
    // Do not pass session data, plugin messages, shell commands, or arbitrary arguments.
    let mut command = Command::new(&path);
    if let Some(parent) = path.parent() {
        command.current_dir(parent);
    }
    command.spawn()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(a: &[&str]) -> Vec<OsString> {
        a.iter().map(OsString::from).collect()
    }
    #[test]
    fn native_default() {
        assert_eq!(parse(args(&[])), Ok(Request::Native));
    }
    #[test]
    fn demo_preserved() {
        assert_eq!(parse(args(&["--demo"])), Ok(Request::Native));
    }
    #[test]
    fn native_flags_preserved() {
        assert_eq!(parse(args(&["--logout-all"])), Ok(Request::Native));
    }
    #[test]
    fn companion_auto() {
        assert_eq!(parse(args(&["--vencord"])), Ok(Request::Companion(None)));
    }
    #[test]
    fn companion_explicit() {
        assert_eq!(
            parse(args(&["--vencord", "Vesktop app"])),
            Ok(Request::Companion(Some("Vesktop app".into())))
        );
    }
    #[test]
    fn rejects_extra() {
        assert!(parse(args(&["--vencord", "file", "arg"])).is_err());
    }
    #[test]
    fn rejects_relative() {
        assert_eq!(
            validate(Path::new("vesktop")).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
    #[test]
    fn rejects_directory() {
        assert_eq!(
            validate(&env::temp_dir()).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
    #[test]
    fn rejects_self() {
        assert_eq!(
            validate(&env::current_exe().unwrap()).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
    #[test]
    fn rejects_missing() {
        assert!(validate(
            &env::temp_dir().join(format!("missing-rustcord-{}", std::process::id()))
        )
        .is_err());
    }
    #[cfg(unix)]
    #[test]
    fn launches_known_fixture() {
        let fixture = ["/usr/bin/true", "/bin/true"]
            .into_iter()
            .map(Path::new)
            .find(|p| p.is_file())
            .unwrap();
        assert!(launch(Some(fixture)).unwrap().wait().unwrap().success());
    }
}
