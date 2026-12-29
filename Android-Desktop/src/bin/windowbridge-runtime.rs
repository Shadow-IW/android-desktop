#![cfg_attr(windows, windows_subsystem = "windows")]
#[path = "../runtime/broker.rs"]
mod broker;
#[path = "../input.rs"]
mod input;
#[path = "../scrcpy_touch.rs"]
mod scrcpy_touch;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
fn command<P: AsRef<std::ffi::OsStr>>(program: P) -> Command {
    let c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = c;
        c.creation_flags(0x08000000);
        c
    }
    #[cfg(not(windows))]
    {
        c
    }
}
struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn configure_local_assets() -> Result<(), String> {
    let Ok(exe) = env::current_exe() else {
        return Ok(());
    };
    let Some(root) = exe.parent().and_then(|p| p.parent()) else {
        return Ok(());
    };
    let assets = root.join("assets");
    let sdk = assets.join("sdk");
    if !sdk.join("emulator").is_dir() {
        return Ok(());
    }
    env::set_var("ANDROID_HOME", &sdk);
    env::set_var("ANDROID_SDK_ROOT", &sdk);
    let template = assets.join("avd");
    let template_ini = template.join("WindowBridge.ini");
    if template_ini.is_file() {
        let base = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir)
            .join("AndroidDesktop").join("data").join("avd");
        fs::create_dir_all(&base).map_err(|e| e.to_string())?;
        let lock = fs::OpenOptions::new().read(true).write(true).create(true)
            .truncate(false).open(base.join("create.lock")).map_err(|e| e.to_string())?;
        let started = Instant::now();
        while lock.try_lock().is_err() {
            if started.elapsed() > Duration::from_secs(90) {
                return Err("Android device setup is busy".into());
            }
            thread::sleep(Duration::from_millis(200));
        }
        let device = base.join("WindowBridge.avd");
        let ini = base.join("WindowBridge.ini");
        if !ini.is_file() {
            fs::create_dir_all(&device).map_err(|e| e.to_string())?;
            let config = device.join("config.ini");
            if !config.is_file() {
                fs::copy(template.join("WindowBridge.avd").join("config.ini"), &config)
                    .map_err(|e| e.to_string())?;
            }
            let text = fs::read_to_string(template_ini).map_err(|e| e.to_string())?;
            let mut updated = String::new();
            for line in text.lines() {
                if line.starts_with("path=") {
                    updated.push_str(&format!("path={}\n", device.display()));
                } else if !line.starts_with("path.rel=") {
                    updated.push_str(line);
                    updated.push('\n');
                }
            }
            fs::write(ini, updated).map_err(|e| e.to_string())?;
        }
        env::set_var("ANDROID_AVD_HOME", base);
        env::set_var("WINDOWBRIDGE_AVD", "WindowBridge");
    }
    let scrcpy = assets.join("scrcpy").join("scrcpy.exe");
    if scrcpy.is_file() {
        env::set_var("WINDOWBRIDGE_SCRCPY", scrcpy);
    }
    env::set_var("ADB", sdk.join("platform-tools").join("adb.exe"));
    Ok(())
}
fn sdk() -> Result<PathBuf, String> {
    let mut paths = Vec::new();
    for key in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(p) = env::var_os(key) {
            paths.push(PathBuf::from(p));
        }
    }
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        paths.push(PathBuf::from(local).join("Android").join("Sdk"));
    }
    paths
        .into_iter()
        .find(|p| {
            p.join("emulator")
                .join(if cfg!(windows) {
                    "emulator.exe"
                } else {
                    "emulator"
                })
                .is_file()
        })
        .ok_or_else(|| {
            "Android SDK emulator not found. Install the SDK or supply it in the offline bundle."
                .into()
        })
}
fn prepare_avd(root: &Path) -> Result<String, String> {
    if let Ok(name) = env::var("WINDOWBRIDGE_AVD") {
        return Ok(name);
    }
    let base = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("AndroidDesktop")
        .join("data")
        .join("avd");
    fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    // Serialize first launch when multiple windows start together.
    let creation_lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(base.join("create.lock"))
        .map_err(|e| e.to_string())?;
    let started = Instant::now();
    while creation_lock.try_lock().is_err() {
        if started.elapsed() > Duration::from_secs(90) {
            return Err("Android device setup is busy".into());
        }
        thread::sleep(Duration::from_millis(200));
    }
    env::set_var("ANDROID_AVD_HOME", &base);
    let name = "WindowBridge";
    if !base.join(format!("{name}.ini")).is_file() {
        let images = root.join("system-images");
        let allow_aosp = env::var("WINDOWBRIDGE_ALLOW_AOSP").as_deref() == Ok("1");
        let image = fs::read_dir(&images)
            .map_err(|_| "Install a Google Play system image in the Android SDK")?
            .filter_map(Result::ok)
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                let level = name
                    .strip_prefix("android-")?
                    .to_string();
                let mut parts = level.split('.');
                let major = parts.next()?.parse::<u32>().ok()?;
                let minor = parts.next().map(str::parse::<u32>).transpose().ok()?.unwrap_or(0);
                if parts.next().is_some() { return None; }
                for variant in ["google_apis_playstore", "default"] {
                    if variant == "default" && !allow_aosp {
                        continue;
                    }
                    if e.path()
                        .join(variant)
                        .join("x86_64")
                        .join("system.img")
                        .is_file()
                    {
                        return Some((variant == "google_apis_playstore", major, minor, level.clone(), variant));
                    }
                }
                None
            })
            .max()
            .ok_or("No suitable x86_64 Android system image is installed")?;
        let manager =
            root.join("cmdline-tools")
                .join("latest")
                .join("bin")
                .join(if cfg!(windows) {
                    "avdmanager.bat"
                } else {
                    "avdmanager"
                });
        if !manager.is_file() {
            return Err("Install Android SDK command-line tools to create the device".into());
        }
        let (_, major, _, level, variant) = image;
        let package = format!("system-images;android-{level};{variant};x86_64");
        let mut child = command(manager)
            .args(["create", "avd", "-n", name, "-k", &package, "-d", "pixel"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(mut input) = child.stdin.take() {
            use std::io::Write;
            let _ = input.write_all(b"no\n");
        }
        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "Could not create Android device: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        if major >= 37 {
            let config = base.join(format!("{name}.avd")).join("config.ini");
            let text = fs::read_to_string(&config).map_err(|e| e.to_string())?;
            let mut updated = text.lines().filter(|line| !line.starts_with("hw.ramSize="))
                .collect::<Vec<_>>().join("\n");
            updated.push_str("\nhw.ramSize=4096\n");
            fs::write(config, updated).map_err(|e| e.to_string())?;
        }
    }
    env::set_var("WINDOWBRIDGE_AVD", name);
    Ok(name.into())
}
fn exe(p: &Path, n: &str) -> PathBuf {
    p.join(format!("{}{}", n, if cfg!(windows) { ".exe" } else { "" }))
}
fn valid_package(p: &str) -> bool {
    p.contains('.')
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
}
// Android returns one component name per line with query-activities --components.
fn launcher_packages(output: &str) -> Vec<String> {
    let mut packages: Vec<String> = output
        .lines()
        .filter_map(|line| line.trim().split_once('/').map(|(pkg, _)| pkg))
        .filter(|pkg| valid_package(pkg) && *pkg != "org.windowbridge.home")
        .map(str::to_owned)
        .collect();
    packages.sort();
    packages.dedup();
    packages
}
fn package(s: &str) -> Option<String> {
    let line = s.lines().find(|l| l.starts_with("package:"))?;
    let v = line.split("name='").nth(1)?.split('\'').next()?;
    if v.contains('.')
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
    {
        Some(v.into())
    } else {
        None
    }
}
fn tool_output(c: &mut Command) -> Result<String, String> {
    let o = c.output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).into_owned());
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}
// Install the bundled home application into the managed Android user data.
// The SDK system image remains unchanged.
fn ensure_home(adb: &Path, serial: &str) -> Result<(), String> {
    const APK: &[u8] = include_bytes!("../../assets/WindowBridge-Home.apk");
    let installed = tool_output(command(adb).args([
        "-s",
        serial,
        "shell",
        "pm",
        "path",
        "org.windowbridge.home",
    ]))
    .unwrap_or_default();
    let root = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("AndroidDesktop")
        .join("guest");
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let slim = root.join("slimmed");
    if !slim.exists() {
        let shell = |a: &[&str]| {
            let _ = command(adb).args(["-s", serial, "shell"]).args(a).output();
        };
        for p in ["com.google.android.youtube", "com.google.android.apps.youtube.music", "com.google.android.apps.maps", "com.google.android.gm", "com.google.android.apps.photos", "com.google.android.videos", "com.google.android.apps.docs", "com.google.android.apps.messaging", "com.google.android.deskclock", "com.google.android.calendar", "com.google.android.apps.wellbeing"] {
            shell(&["pm", "disable-user", "--user", "0", p]);
        }
        shell(&["cmd", "overlay", "enable-exclusive", "--category", "com.android.internal.systemui.navbar.threebutton"]);
        for scale in ["window_animation_scale", "transition_animation_scale", "animator_duration_scale"] {
            shell(&["settings", "put", "global", scale, "0"]);
        }
        let _ = fs::write(&slim, "1");
    }
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let apk = root.join("WindowBridge-Home.apk");
    if installed.lines().any(|l| l.starts_with("package:")) && fs::read(&apk).is_ok_and(|old| old == APK) {
        return Ok(());
    }
    fs::write(&apk, APK).map_err(|e| e.to_string())?;
    let result = tool_output(command(adb).args(["-s", serial, "install", "-r"]).arg(&apk))?;
    if !result.contains("Success") {
        let _ = fs::remove_file(&apk);
        return Err(format!("Home application installation failed: {result}"));
    }
    let result = tool_output(command(adb).args([
        "-s",
        serial,
        "shell",
        "cmd",
        "package",
        "set-home-activity",
        "org.windowbridge.home/.HomeActivity",
    ]))?;
    if result.contains("Error") || result.contains("Exception") {
        return Err(result);
    }
    Ok(())
}
struct InputGuard {
    sender: std::sync::mpsc::Sender<Option<input::Touch>>,
    stopping: std::sync::Arc<std::sync::atomic::AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for InputGuard {
    fn drop(&mut self) {
        self.stopping
            .store(true, std::sync::atomic::Ordering::Release);
        let _ = self.sender.send(None);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn start_tap_input(adb: PathBuf, serial: String, scrcpy: PathBuf) -> InputGuard {
    use std::{
        io::{self, BufRead},
        sync::mpsc,
    };
    let (tx, rx) = mpsc::channel::<Option<input::Touch>>();
    let stopping = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker_stopping = stopping.clone();
    let reader = tx.clone();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Some(event) = input::Touch::parse(&line) {
                if reader.send(Some(event)).is_err() {
                    break;
                }
            }
        }
        let _ = reader.send(None);
    });
    let worker = thread::spawn(move || {
        use std::collections::HashMap;
        let mut connection = scrcpy_touch::TouchConnection::connect(&adb, &serial, &scrcpy).ok();
        let mut active = HashMap::<(u16, u16), (u16, u16)>::new();
        let legacy = |action: &str, x: u16, y: u16| {
            let mut cmd = command(&adb);
            cmd.args(["-s", &serial, "shell", "input"]);
            if action != "tap" {
                cmd.arg("motionevent");
            }
            let _ = cmd
                .arg(action)
                .arg(x.to_string())
                .arg(y.to_string())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        };
        let send = |connection: &mut Option<scrcpy_touch::TouchConnection>,
                    action: u8,
                    origin: (u16, u16),
                    position: (u16, u16)| {
            if let Some(c) = connection.as_mut() {
                let pointer = 1 + ((origin.0 as u64) << 16) + origin.1 as u64;
                c.send(action, pointer, position.0, position.1).is_ok()
            } else {
                legacy(
                    match action {
                        0 => "DOWN",
                        1 => "UP",
                        _ => "MOVE",
                    },
                    position.0,
                    position.1,
                );
                true
            }
        };
        for event in rx {
            if worker_stopping.load(std::sync::atomic::Ordering::Acquire) {
                break;
            }
            let Some(event) = event else {
                break;
            };
            match event {
                input::Touch::Down(x, y) => {
                    let origin = (x, y);
                    if active.contains_key(&origin) || (connection.is_none() && !active.is_empty())
                    {
                        continue;
                    }
                    if send(&mut connection, 0, origin, origin) {
                        active.insert(origin, origin);
                    } else {
                        break;
                    }
                }
                input::Touch::Up(x, y) => {
                    let origin = (x, y);
                    if let Some(position) = active.remove(&origin) {
                        if !send(&mut connection, 1, origin, position) {
                            break;
                        }
                    }
                }
                input::Touch::Move(a, b, x, y) => {
                    let origin = (a, b);
                    if let Some(position) = active.get_mut(&origin) {
                        if !send(&mut connection, 2, origin, (x, y)) {
                            break;
                        }
                        *position = (x, y);
                    }
                }
                input::Touch::Release(a, b, x, y) => {
                    let origin = (a, b);
                    if active.remove(&origin).is_some() && !send(&mut connection, 1, origin, (x, y))
                    {
                        break;
                    }
                }
                input::Touch::Tap(x, y) => {
                    if connection.is_none() {
                        if active.is_empty() {
                            legacy("tap", x, y);
                        }
                    } else if !active.contains_key(&(x, y)) {
                        if send(&mut connection, 0, (x, y), (x, y)) {
                            let _ = send(&mut connection, 1, (x, y), (x, y));
                        }
                    }
                }
            }
        }
        for (origin, position) in active {
            let _ = send(&mut connection, 1, origin, position);
        }
    });
    InputGuard {
        sender: tx,
        stopping,
        worker: Some(worker),
    }
}
fn run() -> Result<(), String> {
    configure_local_assets()?;
    let args: Vec<String> = env::args().collect();
    let root = sdk()?;
    env::set_var("ANDROID_HOME", &root);
    let avd = prepare_avd(&root)?;
    if args.get(1).map(String::as_str) == Some("broker") {
        return broker::serve(&root, &avd);
    }
    let adb = exe(&root.join("platform-tools"), "adb");
    let scrcpy = env::var_os("WINDOWBRIDGE_SCRCPY")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("scrcpy"));
    match args.get(1).map(String::as_str) {
        Some("full") => {
            let lease = broker::acquire(&root, &avd, || true)?;
            let _primary = broker::primary_display(&root, &avd)?;
            ensure_home(&adb, &lease.serial)?;
            let status = command(&scrcpy)
                .args(["--serial", &lease.serial, "--window-title=Android Emulator"])
                .status()
                .map_err(|e| e.to_string())?;
            return if status.success() {
                Ok(())
            } else {
                Err("Android Emulator could not open".into())
            };
        }
        Some("list") => {
            if !broker::running(&root, &avd) {
                return Err("Android is not running".into());
            }
            let lease = broker::acquire(&root, &avd, || true)?;
            let output = tool_output(command(&adb).args([
                "-s",
                &lease.serial,
                "shell",
                "cmd",
                "package",
                "query-activities",
                "--components",
                "-a",
                "android.intent.action.MAIN",
                "-c",
                "android.intent.category.LAUNCHER",
            ]))?;
            for package in launcher_packages(&output) {
                println!("package:{package}");
            }
            return Ok(());
        }
        Some(cmd @ ("key" | "screenshot")) => {
            if !broker::running(&root, &avd) {
                return Err("Android is not running".into());
            }
            let lease = broker::acquire(&root, &avd, || true)?;
            if cmd == "key" {
                let code = args.get(2).and_then(|v| v.parse::<u16>().ok()).ok_or("Invalid key code")?;
                tool_output(command(&adb).args(["-s", &lease.serial, "shell", "input", "keyevent", &code.to_string()]))?;
            } else {
                let shot = command(&adb).args(["-s", &lease.serial, "exec-out", "screencap", "-p"]).output().map_err(|e| e.to_string())?;
                if !shot.status.success() {
                    return Err("Screenshot failed".into());
                }
                let home = env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(env::temp_dir);
                let dir = home.join("Pictures");
                fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_secs();
                fs::write(dir.join(format!("Android-{stamp}.png")), shot.stdout).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        Some("install") => {
            let apk = args.get(2).ok_or("Missing APK")?;
            if !std::path::Path::new(apk).is_file() {
                return Err("APK not found".into());
            }
            let lease = broker::acquire(&root, &avd, || true)?;
            tool_output(command(&adb).args(["-s", &lease.serial, "install", "-r", apk]))?;
            return Ok(());
        }
        Some("uninstall") => {
            let pkg = args.get(2).ok_or("Missing package name")?;
            if !valid_package(pkg) {
                return Err("Invalid package name".into());
            }
            let lease = broker::acquire(&root, &avd, || true)?;
            tool_output(command(&adb).args(["-s", &lease.serial, "uninstall", pkg]))?;
            return Ok(());
        }
        _ => (),
    }
    if args.get(1).map(String::as_str) != Some("launch") {
        return Err("Use full or launch --apk PATH --host-window HWND".into());
    }
    let val = |key: &str| {
        args.iter()
            .position(|x| x == key)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let apk = val("--apk").ok_or("Missing APK")?;
    let host = val("--host-window").ok_or("Missing host window")?;
    #[cfg(windows)]
    let host_id: usize = host.parse().map_err(|_| "Invalid host window")?;
    #[cfg(windows)]
    if !embed::alive(host_id) {
        return Err("Host window closed".into());
    }
    let installed = apk.strip_prefix("pkg:").map(str::to_string);
    let pkg = if let Some(p) = installed.as_ref() {
        if !valid_package(p) {
            return Err("Invalid package name".into());
        }
        p.clone()
    } else {
        let mut tools: Vec<_> = fs::read_dir(root.join("build-tools"))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .collect();
        tools.sort();
        tools.reverse();
        let aapt = tools
            .iter()
            .map(|p| exe(p, "aapt"))
            .find(|p| p.is_file())
            .ok_or("Install Android build-tools (aapt)")?;
        let info = tool_output(command(aapt).args(["dump", "badging", &apk]))?;
        package(&info).ok_or("Could not read APK package name")?
    };
    // Games use the primary display for touch coordinates. Other apps get
    // separate virtual displays on the same persistent Android device.
    let game = args.iter().any(|a| a == "--game-mode");
    let shared = broker::acquire(&root, &avd, || {
        #[cfg(windows)]
        { embed::alive(host_id) }
        #[cfg(not(windows))]
        { true }
    })?;
    let _primary = if game {
        Some(broker::primary_display(&root, &avd)?)
    } else {
        None
    };
    let serial = shared.serial.clone();
    ensure_home(&adb, &serial)?;
    if installed.is_none() {
        tool_output(command(&adb).args(["-s", &serial, "install", "-r", &apk]))?;
    }
    let _input = if args.iter().any(|a| a == "--input-pipe") {
        Some(start_tap_input(adb.clone(), serial.clone(), scrcpy.clone()))
    } else {
        None
    };
    let title = format!("WindowBridge-{}", std::process::id());
    let mut mirror_command = command(&scrcpy);
    mirror_command.args([
        "--serial",
        &serial,
        &format!("--start-app={pkg}"),
        &format!("--window-title={title}"),
    ]);
    if !game {
        mirror_command.arg("--new-display");
    }
    let mut mirror = Guard(mirror_command.spawn().map_err(|e| e.to_string())?);
    #[cfg(windows)]
    let mirror_hwnd: usize;
    #[cfg(windows)]
    {
        let hwnd: usize = host.parse().map_err(|_| "Invalid host window")?;
        mirror_hwnd = embed::attach(&title, hwnd, &mut mirror.0)?;
    }
    #[cfg(not(windows))]
    {
        let _ = (&host, &title);
    }
    #[cfg(windows)]
    loop {
        if mirror.0.try_wait().map_err(|e| e.to_string())?.is_some() {
            break;
        }
        if !embed::resize(mirror_hwnd, host.parse().unwrap_or(0)) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(200));
    }
    let status = mirror.0.wait().map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("scrcpy exited with an error".into())
    }
}
#[cfg(windows)]
mod embed {
    use std::{
        ffi::c_void,
        process::Child,
        ptr::null,
        thread,
        time::{Duration, Instant},
    };
    type H = *mut c_void;
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(c: *const u16, t: *const u16) -> H;
        fn SetParent(c: H, p: H) -> H;
        fn GetWindowLongPtrW(h: H, i: i32) -> isize;
        fn SetWindowLongPtrW(h: H, i: i32, v: isize) -> isize;
        fn GetClientRect(h: H, r: *mut Rect) -> i32;
        fn MoveWindow(h: H, x: i32, y: i32, w: i32, hh: i32, r: i32) -> i32;
        fn IsWindow(h: H) -> i32;
        fn GetDlgItem(h: H, id: i32) -> H;
        fn IsWindowVisible(h: H) -> i32;
        fn ShowWindow(h: H, n: i32) -> i32;
    }
    pub fn alive(host: usize) -> bool {
        unsafe { IsWindow(host as H) != 0 }
    }
    pub fn resize(child: usize, host: usize) -> bool {
        unsafe {
            let h = host as H;
            let child = child as H;
            if IsWindow(h) == 0 || IsWindow(child) == 0 {
                return false;
            }
            let mut r = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetClientRect(h, &mut r);
            let panel = GetDlgItem(h, 203);
            let width = if !panel.is_null() && IsWindowVisible(panel) != 0 {
                r.right - 298
            } else {
                r.right - 56
            };
            MoveWindow(child, 0, 40, width.max(1), (r.bottom - 40).max(1), 1);
            true
        }
    }
    pub fn attach(title: &str, host: usize, child: &mut Child) -> Result<usize, String> {
        unsafe {
            let text: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
            let start = Instant::now();
            let window = loop {
                let w = FindWindowW(null(), text.as_ptr());
                if !w.is_null() {
                    break w;
                }
                if child.try_wait().map_err(|e| e.to_string())?.is_some() {
                    return Err("scrcpy exited before opening".into());
                }
                if start.elapsed() > Duration::from_secs(30) {
                    return Err("Window not found".into());
                }
                thread::sleep(Duration::from_millis(100));
            };
            let parent = host as H;
            if IsWindow(parent) == 0 {
                return Err("Host window closed".into());
            }
            let style = GetWindowLongPtrW(window, -16);
            SetWindowLongPtrW(window, -16, (style & !0x80cf0000isize) | 0x40000000);
            SetParent(window, parent);
            let mut r = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetClientRect(parent, &mut r);
            MoveWindow(window, 0, 40, (r.right - 56).max(1), (r.bottom - 40).max(1), 1);
            ShowWindow(window, 5);
            Ok(window as usize)
        }
    }
}
#[path = "../runtime/first.rs"]
mod first;
#[path = "../runtime/update.rs"]
mod update;

fn main() {
    if env::args().nth(1).as_deref() == Some("update-check") {
        let started = update::check(&|version| {
            #[cfg(windows)]
            unsafe {
                #[link(name = "user32")]
                extern "system" {
                    fn MessageBoxW(h: usize, t: *const u16, c: *const u16, f: u32) -> i32;
                }
                let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
                let text = wide(&format!("يتوفر إصدار جديد {version}. هل تريد تحديثه الآن؟"));
                return MessageBoxW(0, text.as_ptr(), wide("تحديث").as_ptr(), 0x24) == 6;
            }
            #[cfg(not(windows))]
            {
                let _ = version;
                false
            }
        });
        std::process::exit(if started { 10 } else { 0 });
    }
    if env::args().nth(1).as_deref() == Some("setup") {
        #[cfg(windows)]
        first::window::show();
        return;
    }
    if let Err(e) = run() {
        if e == "Host window closed" {
            return;
        }
        eprintln!("{e}");
        // Background commands report through stderr; the manager decides what to show.
        if matches!(env::args().nth(1).as_deref(), Some("list" | "install" | "uninstall" | "broker" | "key" | "screenshot")) {
            std::process::exit(1);
        }
        #[cfg(windows)]
        unsafe {
            #[link(name = "user32")]
            extern "system" {
                fn MessageBoxW(h: usize, t: *const u16, c: *const u16, f: u32) -> i32;
            }
            let t: Vec<u16> = e.encode_utf16().chain(Some(0)).collect();
            let c: Vec<u16> = "WindowBridge runtime"
                .encode_utf16()
                .chain(Some(0))
                .collect();
            MessageBoxW(0, t.as_ptr(), c.as_ptr(), 0);
        }
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn taps() {
        assert_eq!(
            input::Touch::parse("120 480"),
            Some(input::Touch::Tap(120, 480))
        );
        assert!(input::Touch::parse("1 2 extra").is_none());
        assert!(input::Touch::parse("1 ;").is_none());
    }
    #[test]
    fn parse() {
        assert_eq!(
            package("package: name='org.example.app' versionCode='1'"),
            Some("org.example.app".into())
        );
        assert!(package("package: name='bad;cmd.x'").is_none());
    }
    #[test]
    fn launcher_list_includes_system_apps_and_deduplicates() {
        let output = "2 activities found:\n  com.android.vending/.AssetBrowserActivity\n  org.example.game/.Main\n  org.example.game/.Other\n  org.windowbridge.home/.HomeActivity\n  bad;name/.Main\n";
        assert_eq!(
            launcher_packages(output),
            vec![
                "com.android.vending".to_string(),
                "org.example.game".to_string()
            ]
        );
    }
}
