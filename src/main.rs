use anyhow::{bail, Context, Result};
use clap::Parser;
use std::path::Path;
use std::process::Stdio;
use tokio::process::Command;
use tokio::signal;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetMessageW, GetWindowRect, SetWindowPos, ShowWindow,
    MSG, SWP_NOZORDER, SWP_SHOWWINDOW, SW_MAXIMIZE, SW_MINIMIZE, WM_HOTKEY,
};

#[derive(Parser)]
#[command(name = "zeromouse")]
#[command(
    about = "A high-performance daemon for mousemaster with native window snapping and global hotkeys",
    long_about = None
)]
struct Cli {
    #[arg(long, help = "Snap the active window in a direction and exit")]
    snap: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logger (default to debug level)
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("debug")).init();

    let cli = Cli::parse();

    if let Some(direction) = cli.snap {
        log::debug!("Executing window snap: {}", direction);
        return snap_window(&direction);
    }

    log::info!("Starting zeromouse...");

    // Find paths
    let current_exe = std::env::current_exe().context("Failed to get current executable path")?;
    let current_dir = current_exe.parent().unwrap();

    // Check for mousemaster.exe
    let mut mousemaster_path = current_dir.join("mousemaster.exe");
    if !mousemaster_path.exists() {
        log::debug!("mousemaster.exe not found in executable directory, checking current directory");
        if let Ok(cwd) = std::env::current_dir() {
            let cwd_exe = cwd.join("mousemaster.exe");
            if cwd_exe.exists() {
                mousemaster_path = cwd_exe;
            }
        }
    }
    if !mousemaster_path.exists() {
        log::debug!("mousemaster.exe not found, checking compile-time manifest directory");
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let manifest_exe = manifest_dir.join("mousemaster.exe");
        if manifest_exe.exists() {
            mousemaster_path = manifest_exe;
        }
    }

    // Ensure the path is absolute for reliable subprocess spawning
    if mousemaster_path.is_relative() {
        if let Ok(cwd) = std::env::current_dir() {
            mousemaster_path = cwd.join(&mousemaster_path);
        }
    }

    if !mousemaster_path.exists() {
        bail!(
            "Could not find mousemaster.exe at {:?}. Please ensure it is in the same directory as this daemon, the current working directory, or the workspace directory.",
            mousemaster_path
        );
    }

    // Spawn mousemaster.exe as a subprocess
    log::info!("Spawning mousemaster subprocess: {:?}", mousemaster_path);
    let mut mousemaster_child = Command::new(&mousemaster_path)
        .current_dir(mousemaster_path.parent().unwrap_or(Path::new(".")))
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .context("Failed to spawn mousemaster.exe process")?;

    // Resolve mousemaster.properties path
    let properties_path = mousemaster_path.with_file_name("mousemaster.properties");
    let (up_c, down_c, left_c, right_c) = load_direction_keys(&properties_path);

    let mut top_left = 'u';
    let mut top_right = 'o';
    let mut bottom_left = 'n';
    let mut bottom_right = 'm';

    if up_c == 'w' || up_c == 'W' {
        top_left = 'q';
        top_right = 'e';
        bottom_left = 'z';
        bottom_right = 'x';
    } else if up_c == 'i' || up_c == 'I' {
        top_left = 'u';
        top_right = 'o';
        bottom_left = 'n';
        bottom_right = 'm';
    }

    let left_key = left_c.to_ascii_uppercase();
    let right_key = right_c.to_ascii_uppercase();
    let up_key = up_c.to_ascii_uppercase();
    let down_key = down_c.to_ascii_uppercase();
    let top_left_key = top_left.to_ascii_uppercase();
    let top_right_key = top_right.to_ascii_uppercase();
    let bottom_left_key = bottom_left.to_ascii_uppercase();
    let bottom_right_key = bottom_right.to_ascii_uppercase();

    // Spawn Windows hotkey thread for window snapping
    log::info!(
        "Registering global window snap hotkeys (Win+Alt + {}/{}/{}/{}/corners/C)...",
        left_key as char,
        right_key as char,
        up_key as char,
        down_key as char
    );
    std::thread::spawn(move || {
        unsafe {
            const MOD_ALT: u32 = 0x0001;
            const MOD_CONTROL: u32 = 0x0002;
            const MOD_SHIFT: u32 = 0x0004;
            const MOD_WIN: u32 = 0x0008;
            const MOD_NOREPEAT: u32 = 0x4000;
            const MODS: u32 = MOD_ALT | MOD_WIN | MOD_NOREPEAT;
            const MODS_WS: u32 = MOD_ALT | MOD_CONTROL | MOD_SHIFT | MOD_WIN | MOD_NOREPEAT;

            // Register global hotkeys using Win + Alt + Key for window snap
            RegisterHotKey(0, 1, MODS, left_key as u32); // Left
            RegisterHotKey(0, 2, MODS, right_key as u32); // Right
            RegisterHotKey(0, 3, MODS, up_key as u32); // Top (Maximize)
            RegisterHotKey(0, 4, MODS, down_key as u32); // Bottom (Minimize)
            RegisterHotKey(0, 5, MODS, top_left_key as u32); // Top-Left
            RegisterHotKey(0, 6, MODS, top_right_key as u32); // Top-Right
            RegisterHotKey(0, 7, MODS, bottom_left_key as u32); // Bottom-Left
            RegisterHotKey(0, 8, MODS, bottom_right_key as u32); // Bottom-Right
            RegisterHotKey(0, 9, MODS, b'C' as u32); // Center

            // Register global hotkeys using Ctrl + Shift + Alt + Win + [1-9] for workspace switching
            for i in 1..=9 {
                let key_char = b'0' + i as u8;
                RegisterHotKey(0, 9 + i, MODS_WS, key_char as u32);
            }

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, 0, 0, 0) != 0 {
                if msg.message == WM_HOTKEY {
                    let id = msg.wParam;
                    if id >= 1 && id <= 9 {
                        let direction = match id {
                            1 => "left",
                            2 => "right",
                            3 => "top",
                            4 => "bottom",
                            5 => "top-left",
                            6 => "top-right",
                            7 => "bottom-left",
                            8 => "bottom-right",
                            9 => "center",
                            _ => continue,
                        };
                        log::debug!("Hotkey window snap triggered: {}", direction);
                        if let Err(e) = snap_window(direction) {
                            log::error!("Failed to snap window: {:?}", e);
                        }
                    } else if id >= 10 && id <= 18 {
                        let desktop_idx = (id - 10) as u32;
                        log::debug!("Hotkey switch desktop triggered: {}", desktop_idx + 1);
                        if let Err(e) = winvd::switch_desktop(desktop_idx) {
                            log::error!("Failed to switch desktop index {}: {:?}", desktop_idx, e);
                        }
                    }
                }
            }

            // Unregister hotkeys when exiting
            for id in 1..=18 {
                UnregisterHotKey(0, id);
            }
        }
    });

    log::info!("Daemon is running. Press Ctrl+C to stop.");

    tokio::select! {
        _ = signal::ctrl_c() => {
            log::info!("Ctrl+C received, shutting down...");
        }
        status = mousemaster_child.wait() => {
            match status {
                Ok(s) => log::info!("mousemaster subprocess exited with status: {}", s),
                Err(e) => log::error!("Error waiting for mousemaster subprocess: {:?}", e),
            }
        }
    }

    // Clean up subprocess
    log::info!("Terminating mousemaster subprocess...");
    let _ = mousemaster_child.kill().await;

    Ok(())
}

/// Executes the window snap logic on the foreground window.
fn snap_window(direction: &str) -> Result<()> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd == 0 {
            bail!("No foreground window found");
        }

        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor == 0 {
            bail!("Failed to get monitor from window");
        }

        let mut monitor_info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            rcMonitor: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            rcWork: RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            },
            dwFlags: 0,
        };

        let ok = GetMonitorInfoW(monitor, &mut monitor_info as *mut _ as *mut _);
        if ok == 0 {
            bail!("Failed to get monitor info");
        }

        let work = monitor_info.rcWork;
        let monitor_width = work.right - work.left;
        let monitor_height = work.bottom - work.top;

        match direction {
            "top" | "maximize" => {
                ShowWindow(hwnd, SW_MAXIMIZE);
                return Ok(());
            }
            "bottom" | "minimize" => {
                ShowWindow(hwnd, SW_MINIMIZE);
                return Ok(());
            }
            _ => {}
        }

        let (x, y, w, h) = match direction {
            "left" => (work.left, work.top, monitor_width / 2, monitor_height),
            "right" => (
                work.left + monitor_width / 2,
                work.top,
                monitor_width / 2,
                monitor_height,
            ),
            "top-left" => (work.left, work.top, monitor_width / 2, monitor_height / 2),
            "top-right" => (
                work.left + monitor_width / 2,
                work.top,
                monitor_width / 2,
                monitor_height / 2,
            ),
            "bottom-left" => (
                work.left,
                work.top + monitor_height / 2,
                monitor_width / 2,
                monitor_height / 2,
            ),
            "bottom-right" => (
                work.left + monitor_width / 2,
                work.top + monitor_height / 2,
                monitor_width / 2,
                monitor_height / 2,
            ),
            "center" => {
                let mut rect = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetWindowRect(hwnd, &mut rect);
                let win_w = rect.right - rect.left;
                let win_h = rect.bottom - rect.top;
                (
                    work.left + (monitor_width - win_w) / 2,
                    work.top + (monitor_height - win_h) / 2,
                    win_w,
                    win_h,
                )
            }
            _ => bail!("Unknown snap direction: {}", direction),
        };

        SetWindowPos(hwnd, 0, x, y, w, h, SWP_SHOWWINDOW | SWP_NOZORDER);
    }

    Ok(())
}

/// Loads the direction keys from mousemaster.properties, defaulting to IJKL.
fn load_direction_keys(properties_path: &Path) -> (char, char, char, char) {
    use std::fs::File;
    use std::io::{BufRead, BufReader};

    let mut up = 'i';
    let mut down = 'k';
    let mut left = 'j';
    let mut right = 'l';

    if let Ok(file) = File::open(properties_path) {
        let reader = BufReader::new(file);
        for line in reader.lines().flatten() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                let v = v.trim();
                if k == "key-alias.up" {
                    if let Some(c) = v.chars().next() {
                        up = c;
                    }
                } else if k == "key-alias.down" {
                    if let Some(c) = v.chars().next() {
                        down = c;
                    }
                } else if k == "key-alias.left" {
                    if let Some(c) = v.chars().next() {
                        left = c;
                    }
                } else if k == "key-alias.right" {
                    if let Some(c) = v.chars().next() {
                        right = c;
                    }
                }
            }
        }
    }
    (up, down, left, right)
}
