#![cfg_attr(windows, windows_subsystem = "windows")]
use std::process::Command;
fn main() {
    let result = (|| -> Result<(), String> {
        let dir = std::env::current_exe().map_err(|e| e.to_string())?;
        let runtime = dir.with_file_name("windowbridge-runtime.exe");
        if Command::new(&runtime).arg("update-check").status().is_ok_and(|s| s.code() == Some(10)) {
            return Ok(());
        }
        let assets = dir.parent().and_then(|p| p.parent()).ok_or("Bad install folder")?.join("assets");
        // The AVD files are written last, so they mark a finished setup.
        let ready = || assets.join("avd").join("WindowBridge.ini").is_file();
        if !ready() {
            Command::new(&runtime).arg("setup").status().map_err(|e| e.to_string())?;
            if !ready() {
                return Ok(());
            }
        }
        let status = Command::new(&runtime)
            .arg("full")
            .status()
            .map_err(|e| e.to_string())?;
        let _ = status; // the runtime shows its own error message
        Ok(())
    })();
    if let Err(error) = result {
        #[cfg(windows)]
        unsafe {
            #[link(name = "user32")]
            extern "system" {
                fn MessageBoxW(h: usize, t: *const u16, c: *const u16, f: u32) -> i32;
            }
            let text: Vec<u16> = error.encode_utf16().chain(Some(0)).collect();
            let title: Vec<u16> = "Android Emulator".encode_utf16().chain(Some(0)).collect();
            MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x10);
        }
        #[cfg(not(windows))]
        eprintln!("{error}");
    }
}
