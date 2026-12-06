// Independent-client launcher prototype; no Vencord code is included.
use std::{
    env,
    ffi::{OsStr, OsString},
    io,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, PartialEq, Eq)]
enum Mode {
    Native(bool),
    Companion(PathBuf),
}

fn parse(args: Vec<OsString>) -> Result<Mode, &'static str> {
    match args.as_slice() {
        [mode] if mode == "--native" => Ok(Mode::Native(false)),
        [mode] if mode == "--demo" => Ok(Mode::Native(true)),
        [mode, path] if mode == "--companion" => Ok(Mode::Companion(PathBuf::from(path))),
        _ => Err("Usage: RustCordLauncher.exe --demo | --native | --companion <absolute-path-to-independent-client.exe>"),
    }
}

fn validate_exe(path: &Path) -> io::Result<PathBuf> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected an absolute .exe path",
        ));
    }
    let path = path.canonicalize()?;
    if !path.is_file()
        || !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected an executable file",
        ));
    }
    if path == env::current_exe()?.canonicalize()? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Cannot launch the launcher recursively",
        ));
    }
    Ok(path)
}

fn main() {
    let mode = match parse(env::args_os().skip(1).collect()) {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    if !cfg!(windows) {
        eprintln!("This prototype targets Windows x64 only.");
        std::process::exit(2);
    }
    let (path, demo) = match mode {
        Mode::Native(demo) => (
            env::current_exe()
                .expect("launcher path")
                .with_file_name("rustcord.exe"),
            demo,
        ),
        Mode::Companion(path) => (path, false),
    };
    let result = validate_exe(&path).and_then(|path| {
        let mut cmd = Command::new(&path);
        if let Some(parent) = path.parent() {
            cmd.current_dir(parent);
        }
        if demo {
            cmd.arg(OsStr::new("--demo"));
        }
        cmd.status()
    });
    match result {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("Launch failed: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(s: &[&str]) -> Vec<OsString> {
        s.iter().map(OsString::from).collect()
    }
    #[test]
    fn native() {
        assert_eq!(parse(args(&["--native"])), Ok(Mode::Native(false)));
    }
    #[test]
    fn demo() {
        assert_eq!(parse(args(&["--demo"])), Ok(Mode::Native(true)));
    }
    #[test]
    fn companion() {
        assert_eq!(
            parse(args(&["--companion", "example.exe"])),
            Ok(Mode::Companion("example.exe".into()))
        );
    }
    #[test]
    fn rejects_unknown() {
        assert!(parse(args(&["--unknown"])).is_err());
    }
    #[test]
    fn rejects_missing_path() {
        assert!(parse(args(&["--companion"])).is_err());
    }
    #[test]
    fn rejects_extra_args() {
        assert!(parse(args(&["--native", "--extra"])).is_err());
    }
    #[test]
    fn rejects_relative_path() {
        assert_eq!(
            validate_exe(Path::new("rustcord.exe")).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
    #[test]
    fn rejects_non_executable() {
        assert_eq!(
            validate_exe(&env::temp_dir().join("not-a-program.txt"))
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
