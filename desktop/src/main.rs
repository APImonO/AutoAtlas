//! AutoAtlas Studio desktop shell.
//!
//! Starts the existing `autoatlas::studio::serve` HTTP server on a free loopback
//! port, then opens a frameless Tauri v2 window that loads that Studio URL.
//! The Studio page (served from `http://127.0.0.1:<port>/`) uses the Tauri
//! global API (`window.__TAURI__`) to drag, minimize, maximize and close this
//! window; see `capabilities/default.json` for the granted permissions.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use tauri::{WebviewUrl, WebviewWindowBuilder};

const APP_TITLE: &str = "AutoAtlas Studio";
const WINDOW_WIDTH: f64 = 1600.0;
const WINDOW_HEIGHT: f64 = 1000.0;
const MIN_WINDOW_WIDTH: f64 = 1280.0;
const MIN_WINDOW_HEIGHT: f64 = 760.0;

/// First loopback port probed for the embedded Studio server.
const PORT_START: u16 = 4317;
/// Number of consecutive ports tried before falling back to an OS-assigned one.
const PORT_ATTEMPTS: u16 = 64;
/// How long we wait for the embedded server to answer `/api/health`.
const SERVER_READY_TIMEOUT: Duration = Duration::from_secs(20);
/// Environment variable used as the second source of the project root.
const ROOT_ENV: &str = "AUTOATLAS_PROJECT_ROOT";

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    if args
        .iter()
        .any(|arg| arg.to_str().is_some_and(|s| s == "--help" || s == "-h"))
    {
        print_help();
        return ExitCode::SUCCESS;
    }

    match run(args.first()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("AutoAtlas Studio: {message}");
            #[cfg(not(debug_assertions))]
            show_error_dialog(&format!("AutoAtlas Studio could not start.\n\n{message}"));
            ExitCode::FAILURE
        }
    }
}

fn run(cli_root: Option<&OsString>) -> Result<(), String> {
    let root = resolve_root(cli_root)?;
    let (port, server_events) = start_studio_server(&root)?;
    let url = format!("http://127.0.0.1:{port}/");

    println!("AutoAtlas Studio desktop");
    println!("  project root: {}", display_path(&root));
    println!("  studio URL:   {url}");

    let setup_url = url.clone();
    let app = tauri::Builder::default()
        .setup(move |app| -> Result<(), Box<dyn std::error::Error>> {
            let parsed_url = setup_url
                .parse()
                .map_err(|err| format!("invalid Studio URL `{setup_url}`: {err}"))?;

            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(parsed_url))
                .title(APP_TITLE)
                .inner_size(WINDOW_WIDTH, WINDOW_HEIGHT)
                .min_inner_size(MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT)
                .decorations(false)
                .resizable(true)
                .center()
                .build()?;

            if let Some(icon) = app.default_window_icon().cloned() {
                let _ = window.set_icon(icon);
            }
            // A launcher that starts us from a hidden console can pass
            // SW_SHOWMINIMIZE / SW_HIDE through STARTUPINFO. This is the main
            // window of a single-window desktop app, so make sure it is
            // actually presented on first launch instead of staying hidden.
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
            println!("[desktop] window ready: label=\"main\" title=\"{APP_TITLE}\" {WINDOW_WIDTH}x{WINDOW_HEIGHT}");
            Ok(())
        })
        .build(tauri::generate_context!())
        .map_err(|err| format!("failed to start the Tauri application: {err}"))?;

    // Blocks until the last window is closed (or the app is asked to exit).
    app.run(|_app_handle, _event| {});

    // The HTTP server runs on a detached daemon thread and ends with this
    // process; dropping the receiver here only releases the readiness channel.
    drop(server_events);
    Ok(())
}

// ---------------------------------------------------------------------------
// Project root resolution
// ---------------------------------------------------------------------------

fn default_project_root() -> PathBuf {
    // Resolved relative to the desktop crate, regardless of the caller's cwd.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("examples")
        .join("polyglot-demo")
}

/// Root resolution order:
/// 1. first CLI argument,
/// 2. `AUTOATLAS_PROJECT_ROOT` environment variable,
/// 3. `../examples/polyglot-demo` relative to the desktop crate.
///
/// Relative CLI / env paths resolve against the current working directory;
/// the built-in default is already absolute.
fn resolve_root(cli_root: Option<&OsString>) -> Result<PathBuf, String> {
    let cwd = env::current_dir()
        .map_err(|err| format!("cannot determine the current directory: {err}"))?;

    let (raw, source) = if let Some(arg) = cli_root {
        (PathBuf::from(arg), "first CLI argument".to_string())
    } else if let Some(env_root) = env::var_os(ROOT_ENV).filter(|value| !value.is_empty()) {
        (PathBuf::from(env_root), format!("{ROOT_ENV} environment variable"))
    } else {
        (
            default_project_root(),
            "built-in default (desktop/../examples/polyglot-demo)".to_string(),
        )
    };

    let candidate = if raw.is_absolute() { raw } else { cwd.join(raw) };
    let root = candidate.canonicalize().map_err(|err| {
        format!(
            "project root `{}` (from {source}) is not accessible: {err}\n\
             Pass a project directory as the first argument or set {ROOT_ENV}.",
            candidate.display()
        )
    })?;
    if !root.is_dir() {
        return Err(format!(
            "project root `{}` (from {source}) is not a directory",
            display_path(&root)
        ));
    }
    Ok(root)
}

/// Strip the Windows verbatim prefix (`\\?\`) for friendlier log output.
fn display_path(path: &Path) -> String {
    let text = path.display().to_string();
    #[cfg(windows)]
    {
        if let Some(rest) = text.strip_prefix(r"\\?\") {
            let bytes = rest.as_bytes();
            if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
                return rest.to_string();
            }
        }
    }
    text
}

// ---------------------------------------------------------------------------
// Embedded Studio HTTP server
// ---------------------------------------------------------------------------

/// Probe `127.0.0.1:4317..=4380` for a free port, falling back to an
/// OS-assigned free loopback port. The listener is dropped immediately because
/// `autoatlas::studio::serve` binds the port itself; readiness is confirmed by
/// polling `/api/health` below, which also catches a lost race for the port.
fn pick_free_port() -> Result<u16, String> {
    for offset in 0..PORT_ATTEMPTS {
        let Some(port) = PORT_START.checked_add(offset) else {
            break;
        };
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return Ok(port);
        }
    }
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|err| format!("no free loopback port is available: {err}"))?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|err| format!("cannot read the OS-assigned loopback port: {err}"))
}

/// Spawn `autoatlas::studio::serve(root, port)` on a background thread and
/// wait until the server answers `GET /api/health` with `200 {"ok":true}`.
/// Returns the chosen port and a receiver that reports an early server exit.
fn start_studio_server(root: &Path) -> Result<(u16, mpsc::Receiver<Result<(), String>>), String> {
    let port = pick_free_port()?;
    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    let server_root = root.to_path_buf();

    thread::Builder::new()
        .name("atlas-studio-http".to_string())
        .spawn(move || {
            let result = autoatlas::studio::serve(&server_root, port)
                .map_err(|err| format!("{err:#}"));
            // If serve returned, the server is gone: let the main thread know.
            let _ = tx.send(result);
        })
        .map_err(|err| format!("could not spawn the Studio HTTP server thread: {err}"))?;

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let deadline = Instant::now() + SERVER_READY_TIMEOUT;
    loop {
        match rx.try_recv() {
            Ok(Ok(())) => {
                return Err(format!(
                    "Studio server on http://{addr}/ stopped before it became ready"
                ));
            }
            Ok(Err(err)) => {
                return Err(format!("Studio server failed on http://{addr}/: {err}"));
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                return Err(format!(
                    "Studio server thread for http://{addr}/ exited unexpectedly"
                ));
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }

        if studio_health_ok(&addr) {
            return Ok((port, rx));
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "timed out after {}s waiting for the Studio server at http://{addr}/",
                SERVER_READY_TIMEOUT.as_secs()
            ));
        }
        thread::sleep(Duration::from_millis(60));
    }
}

/// Minimal blocking HTTP check against the loopback Studio server. Any socket
/// or parse failure simply means "not ready yet" (the caller keeps polling).
fn studio_health_ok(addr: &SocketAddr) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(addr, Duration::from_millis(250)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));

    let request = format!(
        "GET /api/health HTTP/1.1\r\nHost: {addr}\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
    );
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut response = Vec::new();
    if stream.read_to_end(&mut response).is_err() {
        return false;
    }
    let text = String::from_utf8_lossy(&response);
    text.starts_with("HTTP/1.1 200") && (text.contains("\"ok\":true") || text.contains("\"ok\": true"))
}

// ---------------------------------------------------------------------------
// Help / native error dialog (release builds have no console)
// ---------------------------------------------------------------------------

fn print_help() {
    println!("{APP_TITLE} desktop shell");
    println!();
    println!("USAGE:");
    println!("    autoatlas-desktop [PROJECT_ROOT]");
    println!();
    println!("PROJECT_ROOT resolution order:");
    println!("    1. first CLI argument (relative paths resolve from the current directory)");
    println!("    2. {ROOT_ENV} environment variable");
    println!("    3. ../examples/polyglot-demo relative to the desktop crate");
    println!();
    println!("The embedded Atlas Studio server listens on 127.0.0.1 and picks the first free");
    println!("port starting at {PORT_START}; the frameless window loads that URL.");
}

#[cfg(windows)]
mod win_dialog {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            hwnd: *mut core::ffi::c_void,
            lp_text: *const u16,
            lp_caption: *const u16,
            u_type: u32,
        ) -> i32;
    }

    pub fn show(message: &str, caption: &str) {
        let message: Vec<u16> = std::ffi::OsStr::new(message)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let caption: Vec<u16> = std::ffi::OsStr::new(caption)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // MB_OK | MB_ICONERROR | MB_SETFOREGROUND
        let flags = 0x0000_0001 | 0x0000_0010 | 0x0001_0000;
        unsafe {
            MessageBoxW(std::ptr::null_mut(), message.as_ptr(), caption.as_ptr(), flags);
        }
    }
}

#[cfg(windows)]
#[cfg_attr(debug_assertions, allow(dead_code))]
fn show_error_dialog(message: &str) {
    win_dialog::show(message, APP_TITLE);
}

#[cfg(not(windows))]
fn show_error_dialog(_message: &str) {}
