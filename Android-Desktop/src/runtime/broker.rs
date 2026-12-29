//! Owns one Android instance while at least one window holds a lease.
use super::{command, exe, Guard};
use std::{
    collections::hash_map::DefaultHasher,
    fs::{self, File, OpenOptions},
    hash::{Hash, Hasher},
    net::TcpListener,
    path::{Path, PathBuf},
    process::Stdio,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn directory(sdk: &Path, avd: &str) -> PathBuf {
    let mut hash = DefaultHasher::new();
    sdk.hash(&mut hash);
    avd.hash(&mut hash);
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("WindowBridge")
        .join("runtime")
        .join(format!("{:016x}", hash.finish()))
}
fn open(path: &Path) -> Result<File, String> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|e| e.to_string())
}
fn has_leases(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir.join("leases")) else {
        return false;
    };
    let mut active = false;
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file) = open(&path) else {
            active = true;
            continue;
        };
        if file.try_lock().is_err() {
            active = true;
        } else {
            // Avoid removing a lease between creation and acquiring its lock.
            let recent = file
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.elapsed().ok())
                .map(|d| d < Duration::from_secs(10))
                .unwrap_or(true);
            if recent {
                active = true;
            }
            drop(file);
            if !recent {
                let _ = fs::remove_file(path);
            }
        }
    }
    active
}
pub struct Lease {
    _file: Option<File>,
    path: PathBuf,
    pub serial: String,
}

// The full emulator and game controls both use Android's primary display.
// Keep that display exclusive while allowing ordinary virtual displays to coexist.
pub struct PrimaryDisplay {
    _lock: File,
}
pub fn primary_display(sdk: &Path, avd: &str) -> Result<PrimaryDisplay, String> {
    let dir = directory(sdk, avd);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let lock = open(&dir.join("primary-display.lock"))?;
    lock.try_lock().map_err(|_| {
        "The main Android display is already open. Close the full emulator or the active game first."
            .to_string()
    })?;
    Ok(PrimaryDisplay { _lock: lock })
}
impl Drop for Lease {
    fn drop(&mut self) {
        drop(self._file.take());
        let _ = fs::remove_file(&self.path);
    }
}
pub fn acquire(sdk: &Path, avd: &str, alive: impl Fn() -> bool) -> Result<Lease, String> {
    let dir = directory(sdk, avd);
    fs::create_dir_all(dir.join("leases")).map_err(|e| e.to_string())?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let path = dir
        .join("leases")
        .join(format!("{}-{stamp}", std::process::id()));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    file.try_lock().map_err(|e| e.to_string())?;
    let mut lease = Lease {
        _file: Some(file),
        path,
        serial: String::new(),
    };
    let start = Instant::now();
    let mut last_spawn: Option<Instant> = None;
    loop {
        if !alive() {
            return Err("Host window closed".into());
        }
        let lock = open(&dir.join("broker.lock"))?;
        if lock.try_lock().is_ok() {
            let retry = last_spawn
                .map(|t| t.elapsed() > Duration::from_secs(3))
                .unwrap_or(true);
            if retry {
                if last_spawn.is_some() {
                    if let Ok(error) = fs::read_to_string(dir.join("error")) {
                        return Err(error);
                    }
                }
                let _ = fs::remove_file(dir.join("ready"));
                let _ = fs::remove_file(dir.join("error"));
                drop(lock);
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                command(exe)
                    .arg("broker")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| e.to_string())?;
                last_spawn = Some(Instant::now());
            } else {
                drop(lock);
            }
        } else {
            if let Ok(error) = fs::read_to_string(dir.join("error")) {
                return Err(error);
            }
            if let Ok(serial) = fs::read_to_string(dir.join("ready")) {
                lease.serial = serial.trim().to_string();
                if lease.serial.starts_with("emulator-") {
                    return Ok(lease);
                }
            }
        }
        if start.elapsed() > Duration::from_secs(250) {
            return Err("Shared Android startup timed out".into());
        }
        thread::sleep(Duration::from_millis(250));
    }
}
pub fn running(sdk: &Path, avd: &str) -> bool {
    open(&directory(sdk, avd).join("broker.lock"))
        .map(|f| f.try_lock().is_err())
        .unwrap_or(false)
}
pub fn serve(sdk: &Path, avd: &str) -> Result<(), String> {
    let dir = directory(sdk, avd);
    fs::create_dir_all(dir.join("leases")).map_err(|e| e.to_string())?;
    let lock = open(&dir.join("broker.lock"))?;
    if lock.try_lock().is_err() {
        return Ok(());
    }
    let _ = fs::remove_file(dir.join("ready"));
    let _ = fs::remove_file(dir.join("error"));
    let result = (|| {
        let port = (5554..=5682)
            .step_by(2)
            .find(|p| {
                TcpListener::bind(("127.0.0.1", *p)).is_ok()
                    && TcpListener::bind(("127.0.0.1", *p + 1)).is_ok()
            })
            .ok_or("No free emulator port")?;
        let serial = format!("emulator-{port}");
        let mut emulator = Guard(
            command(exe(&sdk.join("emulator"), "emulator"))
                .args([
                    "-avd",
                    avd,
                    "-no-window",
                    "-no-boot-anim",
                    "-port",
                    &port.to_string(),
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| e.to_string())?,
        );
        let adb = exe(&sdk.join("platform-tools"), "adb");
        let start = Instant::now();
        loop {
            if !has_leases(&dir) {
                return Err("Host window closed".into());
            }
            if emulator.0.try_wait().map_err(|e| e.to_string())?.is_some() {
                return Err("Shared emulator exited before boot".into());
            }
            let booted = command(&adb)
                .args(["-s", &serial, "shell", "getprop", "sys.boot_completed"])
                .stderr(Stdio::null())
                .output()
                .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "1")
                .unwrap_or(false);
            if booted {
                break;
            }
            if start.elapsed() > Duration::from_secs(240) {
                return Err("Shared Android boot timed out".into());
            }
            thread::sleep(Duration::from_secs(2));
        }
        fs::write(dir.join("ready"), &serial).map_err(|e| e.to_string())?;
        let mut idle = 0;
        loop {
            if emulator.0.try_wait().map_err(|e| e.to_string())?.is_some() {
                return Err("Shared emulator stopped".into());
            }
            if has_leases(&dir) {
                idle = 0;
            } else {
                idle += 1;
            }
            if idle >= 4 {
                let _ = fs::remove_file(dir.join("ready"));
                let _ = command(&adb)
                    .args(["-s", &serial, "emu", "kill"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                let shutdown = Instant::now();
                while emulator.0.try_wait().map_err(|e| e.to_string())?.is_none()
                    && shutdown.elapsed() < Duration::from_secs(20)
                {
                    thread::sleep(Duration::from_millis(100));
                }
                break;
            }
            thread::sleep(Duration::from_secs(1));
        }
        Ok(())
    })();
    let _ = fs::remove_file(dir.join("ready"));
    if let Err(ref error) = result {
        let _ = fs::write(dir.join("error"), error);
    }
    drop(lock);
    result
}
