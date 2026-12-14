use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CliOptions {
    pub port: Option<u16>,
    pub no_open: bool,
    pub data_dir: Option<PathBuf>,
    pub static_dir: Option<PathBuf>,
    pub show_help: bool,
    pub show_version: bool,
}

pub fn parse_cli_args<I, S>(args: I) -> Result<CliOptions, String>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut opts = CliOptions::default();
    let mut iter = args.into_iter().map(Into::into);
    // Skip argv[0] (binary name)
    let _ = iter.next();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                opts.show_help = true;
            }
            "-V" | "--version" => {
                opts.show_version = true;
            }
            "--no-open" => {
                opts.no_open = true;
            }
            "-p" | "--port" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| "Missing value for --port (expected 1..65535).".to_string())?;
                opts.port = Some(parse_port(&raw)?);
            }
            "--data-dir" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| "Missing path value for --data-dir.".to_string())?;
                if raw.trim().is_empty() {
                    return Err("--data-dir cannot be empty.".to_string());
                }
                opts.data_dir = Some(PathBuf::from(raw));
            }
            "--static-dir" => {
                let raw = iter
                    .next()
                    .ok_or_else(|| "Missing path value for --static-dir.".to_string())?;
                if raw.trim().is_empty() {
                    return Err("--static-dir cannot be empty.".to_string());
                }
                opts.static_dir = Some(PathBuf::from(raw));
            }
            other => {
                if let Some(val) = other.strip_prefix("--port=") {
                    opts.port = Some(parse_port(val)?);
                } else if let Some(val) = other.strip_prefix("--data-dir=") {
                    if val.trim().is_empty() {
                        return Err("--data-dir cannot be empty.".to_string());
                    }
                    opts.data_dir = Some(PathBuf::from(val));
                } else if let Some(val) = other.strip_prefix("--static-dir=") {
                    if val.trim().is_empty() {
                        return Err("--static-dir cannot be empty.".to_string());
                    }
                    opts.static_dir = Some(PathBuf::from(val));
                } else {
                    return Err(format!(
                        "Unknown option '{other}'. Run 'devbox --help' for usage."
                    ));
                }
            }
        }
    }

    Ok(opts)
}

fn parse_port(raw: &str) -> Result<u16, String> {
    let parsed = raw
        .trim()
        .parse::<u16>()
        .map_err(|_| format!("Invalid port '{raw}' (expected integer 1..65535)."))?;
    if parsed == 0 {
        return Err("Port must be between 1 and 65535.".to_string());
    }
    Ok(parsed)
}

pub fn help_text() -> String {
    format!(
        "DevBox v{version} - Local-First Developer Workbench (127.0.0.1)\n\n\
USAGE:\n  \
devbox [OPTIONS]\n\n\
OPTIONS:\n  \
-p, --port <PORT>        Port to bind on 127.0.0.1 (default: 3000 or DEVBOX_PORT)\n      \
--no-open            Start server without opening the default browser\n      \
--data-dir <PATH>    Override SQLite & temp directory (default: OS app data dir)\n      \
--static-dir <PATH>  Serve frontend from disk instead of embedded UI\n  \
-V, --version            Print version and exit\n  \
-h, --help               Print this help message and exit\n",
        version = env!("CARGO_PKG_VERSION")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parser_handles_flags_and_rejects_invalid_port() {
        let opts = parse_cli_args([
            "devbox",
            "--port",
            "3456",
            "--no-open",
            "--data-dir=C:\\Temp\\DevBoxData",
        ])
        .expect("parse valid args");
        assert_eq!(opts.port, Some(3456));
        assert!(opts.no_open);
        assert_eq!(opts.data_dir, Some(PathBuf::from(r"C:\Temp\DevBoxData")));

        assert!(parse_cli_args(["devbox", "--port", "0"]).is_err());
        assert!(parse_cli_args(["devbox", "--unknown"]).is_err());
    }
}
