//! Assemble a local offline installer from an already prepared asset directory.
use std::{
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn create(assets: &Path, output: &Path) -> Result<(), String> {
    let assets = assets.canonicalize().map_err(|e| e.to_string())?;
    for path in [
        "sdk/emulator/emulator.exe",
        "sdk/platform-tools/adb.exe",
        "scrcpy/scrcpy.exe",
        "scrcpy/scrcpy-server",
        "avd/WindowBridge.ini",
        "avd/WindowBridge.avd/config.ini",
    ] {
        if !assets.join(path).is_file() {
            return Err(format!("Missing asset: {path}"));
        }
    }
    fn contains_file(root: &Path, name: &str) -> bool {
        fs::read_dir(root)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .any(|entry| {
                let path = entry.path();
                if path.is_dir() && !entry.file_type().map(|t| t.is_symlink()).unwrap_or(true) {
                    contains_file(&path, name)
                } else {
                    path.is_file() && path.file_name().is_some_and(|n| n == name)
                }
            })
    }
    for (dir, name) in [
        ("sdk/system-images", "system.img"),
        ("sdk/build-tools", "aapt.exe"),
    ] {
        if !contains_file(&assets.join(dir), name) {
            return Err(format!("Missing {name} in {dir}"));
        }
    }
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&assets) {
        return Err("Output must be outside the asset directory".into());
    }
    let output = parent.join(output.file_name().ok_or("Invalid output name")?);
    if output.exists() {
        return Err("Output already exists".into());
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let temp = parent.join(format!(
        "android-desktop-bundle-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir(&temp).map_err(|e| e.to_string())?;
    let temp = Temp(temp);
    let zip = temp.0.join("assets.zip");
    let mut tar = Command::new("tar.exe");
    tar.args(["-a", "-cf"])
        .arg(&zip)
        .arg("-C")
        .arg(&assets)
        .arg(".");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        tar.creation_flags(0x08000000);
    }
    if !tar
        .status()
        .map_err(|e| format!("Cannot start Windows tar.exe: {e}"))?
        .success()
    {
        return Err("Could not compress assets".into());
    }
    let mut base = fs::File::open(std::env::current_exe().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let mut base_len = base.metadata().map_err(|e| e.to_string())?.len();
    if base_len >= 16 {
        base.seek(SeekFrom::End(-16)).map_err(|e| e.to_string())?;
        let mut footer = [0; 16];
        base.read_exact(&mut footer).map_err(|e| e.to_string())?;
        if &footer[8..] == b"WBDATA01" {
            let size = u64::from_le_bytes(footer[..8].try_into().unwrap());
            base_len = base_len
                .checked_sub(size.checked_add(16).ok_or("Invalid existing bundle")?)
                .ok_or("Invalid existing bundle")?;
        }
    }
    base.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut archive = fs::File::open(&zip).map_err(|e| e.to_string())?;
    let size = archive.metadata().map_err(|e| e.to_string())?.len();
    let mut dst = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output)
        .map_err(|e| e.to_string())?;
    let result = (|| -> Result<(), String> {
        if std::io::copy(&mut base.take(base_len), &mut dst).map_err(|e| e.to_string())? != base_len
        {
            return Err("Incomplete installer copy".into());
        }
        std::io::copy(&mut archive, &mut dst).map_err(|e| e.to_string())?;
        dst.write_all(&size.to_le_bytes())
            .and_then(|_| dst.write_all(b"WBDATA01"))
            .and_then(|_| dst.sync_all())
            .map_err(|e| e.to_string())
    })();
    drop(dst);
    if result.is_err() {
        let _ = fs::remove_file(output);
    }
    result
}
