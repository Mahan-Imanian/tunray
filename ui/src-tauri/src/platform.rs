// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! What the shell asks of the system: the engine's connection, links and folders, starting at sign-in.

use std::path::PathBuf;

pub use system::{data_dir, open_engine, open_url, reveal, set_background};

fn engine_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("VPND_PATH") {
        return Some(PathBuf::from(p));
    }
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let core = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../core/target");
    let mut places = Vec::new();
    // The copy the service was set up with is the one its kill switch lets through.
    #[cfg(target_os = "macos")]
    if system::service_current() {
        places.push(PathBuf::from(system::SERVICE_DIR));
    }
    places.push(exe_dir.clone());
    if cfg!(target_os = "linux") {
        // The package, and the same layout inside an AppImage.
        places.push(exe_dir.join("../libexec/tunray"));
    }
    if cfg!(target_os = "macos") {
        places.push(exe_dir.join("../Resources/engine"));
    }
    places.extend([core.join("release"), core.join("debug")]);
    places.into_iter().map(|d| d.join(system::ENGINE)).find(|p| p.exists())
}

fn start_engine() -> Result<(), String> {
    let bin = engine_path().ok_or(format!("The engine ({}) is missing from the install folder", system::ENGINE))?;
    system::spawn_engine(&bin).map_err(|e| format!("Couldn't start the engine: {e}"))
}

/// Puts the system proxy back at sign-in, which the engine does.
#[cfg(unix)]
pub fn restore_proxy() {
    if let Some(bin) = engine_path() {
        let _ = std::process::Command::new(bin).arg("--restore-proxy").status();
    }
}

#[tauri::command]
pub fn get_autostart() -> bool {
    system::autostart()
}

#[tauri::command]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    system::set_autostart(enabled)
}

/// Whether VPN mode still needs the service set up here. Only macOS does that from the app.
#[tauri::command]
pub fn service_needs_setup() -> bool {
    #[cfg(target_os = "macos")]
    return !system::service_current();
    #[cfg(not(target_os = "macos"))]
    false
}

/// Asks for an administrator's password and sets the service up. The engine starts again from the copy it was given.
#[tauri::command]
pub async fn set_up_service(app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        tauri::async_runtime::spawn_blocking(system::install_service).await.map_err(|e| e.to_string())??;
        crate::stop_engine(&app).await;
    }
    let _ = app;
    Ok(())
}

#[cfg(windows)]
mod system {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use tauri::WebviewWindow;
    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

    pub const ENGINE: &str = "tunrayd.exe";

    /// The folder TunRay's own files are kept in.
    pub fn data_dir() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        base.join("app.tunray.desktop")
    }

    pub fn spawn_engine(bin: &Path) -> std::io::Result<()> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        std::process::Command::new(bin).creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS).spawn().map(drop)
    }

    pub async fn open_engine() -> Result<NamedPipeClient, String> {
        let name = vpn_ipc::pipe_name();
        let mut spawned = false;
        for _ in 0..240 {
            match ClientOptions::new().open(&name) {
                // Another account could create this pipe name first. Only trust an engine running as this user.
                Ok(c) if !vpn_ipc::win::pipe_server_is_same_user(&c) => return Err("Another account on this PC is holding TunRay's engine connection".into()),
                Ok(c) => return Ok(c),
                Err(e) if e.raw_os_error() == Some(231) => {}
                Err(_) if !spawned => {
                    super::start_engine()?;
                    spawned = true;
                }
                Err(_) => {}
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        Err("The engine didn't start in time".into())
    }

    pub fn open_url(url: &str) -> Result<(), String> {
        std::process::Command::new("explorer").arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
    }

    /// Explorer wants /select,"path" as one raw argument. Normal quoting breaks paths with spaces.
    pub fn reveal(file: &Path) -> Result<(), String> {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", file.display())).spawn().map(|_| ()).map_err(|e| e.to_string())
    }

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_NAME: &str = "TunRay";
    const OLD_RUN_NAME: &str = "vpn-app";

    pub fn autostart() -> bool {
        winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(RUN_KEY).and_then(|k| k.get_value::<String, _>(RUN_NAME)).is_ok()
    }

    pub fn set_autostart(enabled: bool) -> Result<(), String> {
        let (key, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(RUN_KEY).map_err(|e| e.to_string())?;
        let _ = key.delete_value(OLD_RUN_NAME);
        if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            key.set_value(RUN_NAME, &format!("\"{}\" --tray", exe.display())).map_err(|e| e.to_string())
        } else {
            match key.delete_value(RUN_NAME) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            }
        }
    }

    /// Asks WebView2 to free memory and suspend the page while the window is hidden in the tray.
    pub fn set_background(w: &WebviewWindow, background: bool) {
        let _ = w.with_webview(move |wv| unsafe {
            use webview2_com::Microsoft::Web::WebView2::Win32::*;
            use windows::core::Interface;
            let controller = wv.controller();
            let _ = controller.SetIsVisible(!background);
            let Ok(core) = controller.CoreWebView2() else { return };
            if let Ok(c) = core.cast::<ICoreWebView2_19>() {
                let level = if background { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
                let _ = c.SetMemoryUsageTargetLevel(level);
            }
            if background && let Ok(c) = core.cast::<ICoreWebView2_3>() {
                let _ = c.TrySuspend(None);
            }
        });
    }
}

#[cfg(unix)]
mod system {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use tauri::WebviewWindow;
    use tokio::net::UnixStream;

    pub const ENGINE: &str = "tunrayd";

    fn home() -> PathBuf {
        std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
    }

    /// The folder TunRay's own files are kept in, the same one the engine uses.
    pub fn data_dir() -> PathBuf {
        let base = if cfg!(target_os = "macos") {
            home().join("Library/Application Support")
        } else {
            std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".local/share"))
        };
        base.join("app.tunray.desktop")
    }

    /// Runs a program without waiting for it. Something has to collect it when it ends, or it stays listed.
    fn detach(cmd: &mut std::process::Command) -> std::io::Result<()> {
        use std::os::unix::process::CommandExt;
        use std::process::Stdio;
        // Its own group, so Ctrl+C in a terminal that started the app doesn't reach it.
        let mut child = cmd.process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        std::thread::spawn(move || child.wait());
        Ok(())
    }

    /// The system's own programs mustn't load the libraries an AppImage brings.
    #[cfg(target_os = "linux")]
    fn system_program(name: &str) -> std::process::Command {
        let mut c = std::process::Command::new(name);
        if std::env::var_os("APPIMAGE").is_some() {
            for v in ["LD_LIBRARY_PATH", "GTK_PATH", "GTK_EXE_PREFIX", "GTK_DATA_PREFIX", "GDK_PIXBUF_MODULE_FILE", "GIO_EXTRA_MODULES", "GSETTINGS_SCHEMA_DIR", "PYTHONHOME", "PERLLIB"] {
                c.env_remove(v);
            }
        }
        c
    }

    #[cfg(target_os = "macos")]
    fn system_program(name: &str) -> std::process::Command {
        std::process::Command::new(name)
    }

    pub fn spawn_engine(bin: &Path) -> std::io::Result<()> {
        detach(&mut system_program(&bin.to_string_lossy()))
    }

    pub async fn open_engine() -> Result<UnixStream, String> {
        let name = vpn_ipc::pipe_name();
        let mut spawned = false;
        for _ in 0..240 {
            match UnixStream::connect(&name).await {
                Ok(c) if !c.peer_cred().is_ok_and(|p| p.uid() == vpn_ipc::user_id()) => return Err("Another account on this PC is holding TunRay's engine connection".into()),
                Ok(c) => return Ok(c),
                Err(_) if !spawned => {
                    super::start_engine()?;
                    spawned = true;
                }
                Err(_) => {}
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        Err("The engine didn't start in time".into())
    }

    const OPENER: &str = if cfg!(target_os = "macos") { "/usr/bin/open" } else { "xdg-open" };

    pub fn open_url(url: &str) -> Result<(), String> {
        detach(system_program(OPENER).arg(url)).map_err(|e| e.to_string())
    }

    /// Opens the file manager with the file picked, or at least its folder.
    pub fn reveal(file: &Path) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        return detach(system_program(OPENER).arg("-R").arg(file)).map_err(|e| e.to_string());
        #[cfg(target_os = "linux")]
        {
            let uri = tauri::Url::from_file_path(file).map_err(|()| "Not a full path".to_string())?;
            let picked = system_program("dbus-send")
                .args(["--session", "--print-reply", "--dest=org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems"])
                .arg(format!("array:string:{}", uri.as_str().replace(',', "%2C")))
                .arg("string:")
                .output()
                .is_ok_and(|o| o.status.success());
            if picked {
                return Ok(());
            }
            detach(system_program(OPENER).arg(file.parent().unwrap_or(Path::new("/")))).map_err(|e| e.to_string())
        }
    }

    /// A desktop entry on Linux, a launch agent on macOS.
    fn autostart_file() -> PathBuf {
        if cfg!(target_os = "macos") {
            return home().join("Library/LaunchAgents/app.tunray.desktop.plist");
        }
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".config")).join("autostart/app.tunray.desktop.desktop")
    }

    fn autostart_text(program: &str) -> String {
        if cfg!(target_os = "macos") {
            let program = program.replace('&', "&amp;").replace('<', "&lt;");
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>app.tunray.desktop</string><key>ProgramArguments</key><array><string>{program}</string><string>--tray</string></array><key>RunAtLoad</key><true/></dict></plist>\n"
            )
        } else {
            // Inside quotes the format gives these characters a meaning, and % everywhere.
            let quoted: String = program.chars().flat_map(|c| match c {
                '"' | '`' | '$' => vec!['\\', '\\', c],
                '\\' => vec!['\\'; 4],
                '%' => vec!['%', '%'],
                c => vec![c],
            }).collect();
            format!("[Desktop Entry]\nType=Application\nName=TunRay\nExec=\"{quoted}\" --tray\nIcon=TunRay\nX-GNOME-Autostart-enabled=true\n")
        }
    }

    pub fn autostart() -> bool {
        autostart_file().exists()
    }

    pub fn set_autostart(enabled: bool) -> Result<(), String> {
        let file = autostart_file();
        if !enabled {
            return match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            };
        }
        // An AppImage runs from a mount that changes each time, so its own file is named.
        let program = std::env::var_os("APPIMAGE").map(PathBuf::from).map_or_else(std::env::current_exe, Ok).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(file.parent().unwrap_or(Path::new("/"))).map_err(|e| e.to_string())?;
        std::fs::write(file, autostart_text(&program.to_string_lossy())).map_err(|e| e.to_string())
    }

    /// vpn-svc's INSTALL_DIR.
    #[cfg(target_os = "macos")]
    pub const SERVICE_DIR: &str = "/Library/Application Support/TunRay";

    #[cfg(target_os = "macos")]
    fn bundled_engine() -> Option<PathBuf> {
        Some(std::env::current_exe().ok()?.parent()?.join("../Resources/engine"))
    }

    /// The installed service came from this version of the app.
    #[cfg(target_os = "macos")]
    pub fn service_current() -> bool {
        let same = |name: &str| {
            let ours = std::fs::read(bundled_engine()?.join(name)).ok()?;
            Some(std::fs::read(Path::new(SERVICE_DIR).join(name)).ok()? == ours)
        };
        Path::new("/Library/LaunchDaemons/app.tunray.svc.plist").exists() && ["tunray-svc", "tunrayd"].iter().all(|n| same(n) == Some(true))
    }

    #[cfg(target_os = "macos")]
    pub fn install_service() -> Result<(), String> {
        let svc = bundled_engine().map(|d| d.join("tunray-svc")).filter(|p| p.exists()).ok_or("The service is missing from the app. Download TunRay again.")?;
        // The path is an argument, so nothing in it is read as a command.
        let script = "on run argv\ndo shell script (quoted form of item 1 of argv) & \" install\" with prompt \"TunRay sets up its VPN mode service.\" with administrator privileges\nend run";
        let out = std::process::Command::new("/usr/bin/osascript").args(["-e", script]).arg(svc).output().map_err(|e| e.to_string())?;
        if out.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&out.stderr);
        // -128 is the prompt's Cancel.
        Err(if said.contains("-128") { "cancelled".into() } else { said.trim().to_string() })
    }

    /// WebKit slows a hidden page down by itself.
    pub fn set_background(_: &WebviewWindow, _: bool) {}

    #[cfg(all(test, target_os = "linux"))]
    mod tests {
        use super::*;

        #[test]
        fn autostart_paths_are_quoted() {
            let t = autostart_text("/opt/My Apps/100%/TunRay");
            assert!(t.contains("Exec=\"/opt/My Apps/100%%/TunRay\" --tray\n"), "{t}");
        }
    }
}
