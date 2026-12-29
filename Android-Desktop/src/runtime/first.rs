use std::{fs, path::{Path, PathBuf}, process::Command};
const REPO: &str = "https://dl.google.com/android/repository/";

/// Returns (url, sha1) of the stable Windows archive of one SDK package.
pub fn find(xml: &str, package: &str) -> Option<(String, String)> {
    let start = format!("<remotePackage path=\"{package}\"");
    for block in xml.split(start.as_str()).skip(1) {
        let block = block.split("</remotePackage>").next()?;
        if !block.contains("ref=\"channel-0\"") {
            continue;
        }
        for a in block.split("<archive>").skip(1) {
            let a = a.split("</archive>").next()?;
            if a.contains("<host-os>") && !a.contains("<host-os>windows</host-os>") {
                continue;
            }
            let url = a.split("<url>").nth(1)?.split('<').next()?;
            let sum = a.split("</checksum>").next()?.rsplit('>').next()?;
            return Some((url.into(), sum.into()));
        }
    }
    None
}

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    let out = c.args(args).output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!("{program} failed: {}", String::from_utf8_lossy(&out.stderr)))
    }
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap_or_default()
}

fn fetch(url: &str, to: &Path) -> Result<(), String> {
    run("curl.exe", &["-sSL", "--fail", "--retry", "5", "-C", "-", "-o", path(to), url]).map(|_| ())
}

/// Download, verify, unpack; the archive's single top folder becomes `dest`.
fn package(tmp: &Path, base: &str, found: (String, String), dest: &Path) -> Result<(), String> {
    let (url, sha1) = found;
    let url = if url.starts_with("https://") { url } else { format!("{base}{url}") };
    let zip = tmp.join("package.zip");
    let _ = fs::remove_file(&zip);
    fetch(&url, &zip)?;
    if !sha1.is_empty() {
        let hash = run("certutil.exe", &["-hashfile", path(&zip), "SHA1"])?.replace(' ', "").to_lowercase();
        if !hash.contains(&sha1.to_lowercase()) {
            return Err("Download is damaged. Try again.".into());
        }
    }
    let out = tmp.join("out");
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    run("tar.exe", &["-xf", path(&zip), "-C", path(&out)])?;
    let top = fs::read_dir(&out).map_err(|e| e.to_string())?.flatten().find(|e| e.path().is_dir()).ok_or("Empty archive")?;
    let _ = fs::remove_dir_all(dest);
    fs::create_dir_all(dest.parent().ok_or("Bad path")?).map_err(|e| e.to_string())?;
    fs::rename(top.path(), dest).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&zip);
    Ok(())
}

pub fn install(status: &dyn Fn(&str)) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let assets = exe.parent().and_then(Path::parent).ok_or("Bad install folder")?.join("assets");
    let (sdk, tmp) = (assets.join("sdk"), assets.join("downloads"));
    fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    fs::create_dir_all(sdk.join("platforms")).map_err(|e| e.to_string())?;
    let xml = |url: String, name: &str| -> Result<String, String> {
        let file = tmp.join(name);
        let _ = fs::remove_file(&file);
        fetch(&url, &file)?;
        fs::read_to_string(file).map_err(|e| e.to_string())
    };
    status("جاري التحضير... (1/6)");
    let main = xml(format!("{REPO}repository2-3.xml"), "repo.xml")?;
    let image_base = format!("{REPO}sys-img/google_apis_playstore/");
    let images = xml(format!("{image_base}sys-img2-3.xml"), "images.xml")?;
    let need = |x: &str, p: &str| find(x, p).ok_or(format!("Package not found: {p}"));
    for (step, name, dest) in [
        (2, "platform-tools", sdk.join("platform-tools")),
        (3, "emulator", sdk.join("emulator")),
        (4, "build-tools;35.0.0", sdk.join("build-tools").join("35.0.0")),
    ] {
        if !dest.join("source.properties").exists() {
            status(&format!("جاري تنزيل المكونات... ({step}/6)"));
            package(&tmp, REPO, need(&main, name)?, &dest)?;
        }
    }
    let image = sdk.join("system-images").join("android-36").join("google_apis_playstore").join("x86_64");
    if !image.join("source.properties").exists() {
        status("جاري تنزيل أندرويد، قد يأخذ وقتاً طويلاً... (5/6)");
        package(&tmp, &image_base, need(&images, "system-images;android-36;google_apis_playstore;x86_64")?, &image)?;
    }
    if !assets.join("scrcpy").join("scrcpy.exe").exists() {
        status("جاري تنزيل أدوات العرض... (6/6)");
        let url = "https://github.com/Genymobile/scrcpy/releases/download/v4.0/scrcpy-win64-v4.0.zip";
        package(&tmp, "", (url.into(), String::new()), &assets.join("scrcpy"))?;
    }
    let avd = assets.join("avd").join("WindowBridge.avd");
    fs::create_dir_all(&avd).map_err(|e| e.to_string())?;
    let config = "AvdId=WindowBridge\nPlayStore.enabled=true\nabi.type=x86_64\nhw.cpu.arch=x86_64\nhw.cpu.ncore=2\nhw.ramSize=2048\nhw.lcd.width=720\nhw.lcd.height=1280\nhw.lcd.density=320\nhw.keyboard=yes\nhw.gpu.enabled=yes\nhw.gpu.mode=auto\nhw.camera.back=none\nhw.camera.front=none\ndisk.dataPartition.size=6G\nimage.sysdir.1=system-images/android-36/google_apis_playstore/x86_64/\ntag.id=google_apis_playstore\ntarget=android-36\n";
    fs::write(avd.join("config.ini"), config).map_err(|e| e.to_string())?;
    fs::write(assets.join("avd").join("WindowBridge.ini"), "avd.ini.encoding=UTF-8\npath=WindowBridge.avd\ntarget=android-36\n").map_err(|e| e.to_string())?;
    let _ = fs::remove_dir_all(&tmp);
    let emulator = sdk.join("emulator").join("emulator.exe");
    run(path(&emulator), &["-accel-check"]).map_err(|_| "Enable Virtualization in BIOS and Windows Hypervisor Platform, then run Android First Setup again.".to_string())?;
    Ok(())
}

#[cfg(windows)]
pub mod window {
    use std::{ffi::c_void, ptr::null_mut, sync::atomic::{AtomicBool, Ordering}};
    type H = *mut c_void;
    #[repr(C)]
    struct Class { style: u32, proc_: unsafe extern "system" fn(H, u32, usize, isize) -> isize, c: i32, w: i32, instance: H, icon: H, cursor: H, brush: H, menu: *const u16, name: *const u16 }
    #[repr(C)]
    struct Msg { h: H, m: u32, w: usize, l: isize, t: u32, x: i32, y: i32, p: u32 }
    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(c: *const Class) -> u16;
        fn CreateWindowExW(e: u32, c: *const u16, t: *const u16, s: u32, x: i32, y: i32, w: i32, h: i32, p: H, m: H, i: H, l: H) -> H;
        fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
        fn GetMessageW(m: *mut Msg, h: H, a: u32, b: u32) -> i32;
        fn TranslateMessage(m: *const Msg) -> i32;
        fn DispatchMessageW(m: *const Msg) -> isize;
        fn SetWindowTextW(h: H, t: *const u16) -> i32;
        fn EnableWindow(h: H, e: i32) -> i32;
        fn GetDlgItem(h: H, id: i32) -> H;
        fn PostQuitMessage(c: i32);
        fn SendMessageW(h: H, m: u32, w: usize, l: isize) -> isize;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateFontW(a: i32, b: i32, c: i32, d: i32, e: i32, f: u32, g: u32, h: u32, i: u32, j: u32, k: u32, l: u32, m: u32, n: *const u16) -> H;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(h: H, op: *const u16, file: *const u16, p: *const u16, d: *const u16, show: i32) -> H;
    }
    static BUSY: AtomicBool = AtomicBool::new(false);
    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    unsafe fn text(h: H, id: i32, s: &str) { SetWindowTextW(GetDlgItem(h, id), wide(s).as_ptr()); }
    unsafe extern "system" fn proc_(h: H, m: u32, w: usize, l: isize) -> isize {
        match (m, w & 0xffff) {
            (0x0111, 1) if !BUSY.swap(true, Ordering::SeqCst) => {
                EnableWindow(GetDlgItem(h, 1), 0);
                let window = h as usize;
                std::thread::spawn(move || {
                    let h = window as H;
                    let result = super::install(&|s| unsafe { text(h, 10, s) });
                    unsafe {
                        match result {
                            Ok(()) => { text(h, 10, "تم الإعداد. أغلق هذه النافذة ليبدأ المحاكي."); text(h, 2, "إغلاق"); }
                            Err(e) => { if let Ok(exe) = std::env::current_exe() { let _ = std::fs::write(exe.with_file_name("setup-error.txt"), &e); } text(h, 10, &format!("تعذر الإعداد:\n{e}")); text(h, 1, "إعادة المحاولة"); EnableWindow(GetDlgItem(h, 1), 1); }
                        }
                    }
                    BUSY.store(false, Ordering::SeqCst);
                });
                0
            }
            (0x0111, 2) => { PostQuitMessage(0); 0 }
            (0x0111, 3) => {
                ShellExecuteW(h, wide("open").as_ptr(), wide("https://developer.android.com/studio/terms").as_ptr(), std::ptr::null(), std::ptr::null(), 1);
                0
            }
            (0x0010, _) => { PostQuitMessage(0); 0 }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
    pub fn show() {
        unsafe {
            let name = wide("AndroidFirstSetup");
            let class = Class { style: 0, proc_, c: 0, w: 0, instance: null_mut(), icon: null_mut(), cursor: null_mut(), brush: 6 as H, menu: std::ptr::null(), name: name.as_ptr() };
            RegisterClassW(&class);
            let h = CreateWindowExW(0, name.as_ptr(), wide("إعداد أندرويد").as_ptr(), 0x10ca0000, 200, 150, 500, 260, null_mut(), null_mut(), null_mut(), null_mut());
            let add = |kind: &str, label: &str, id: usize, x, y, w, height| {
                let c = CreateWindowExW(0, wide(kind).as_ptr(), wide(label).as_ptr(), 0x50000000 | u32::from(kind == "STATIC"), x, y, w, height, h, id as H, null_mut(), null_mut());
                SendMessageW(c, 0x30, CreateFontW(-15, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr()) as usize, 1);
            };
            add("STATIC", "سيتم تنزيل مكونات أندرويد من Google (عدة جيجابايت).\nبالضغط على «أوافق» فأنت توافق على شروط Android SDK.", 10, 20, 20, 444, 90);
            add("BUTTON", "قراءة الشروط", 3, 20, 140, 130, 40);
            add("BUTTON", "إلغاء", 2, 180, 140, 130, 40);
            add("BUTTON", "أوافق", 1, 340, 140, 130, 40);
            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn picks_stable_windows_archive() {
        let x = r#"<remotePackage path="emulator"><channelRef ref="channel-3"/><archive><url>beta.zip</url></archive></remotePackage><remotePackage path="emulator"><channelRef ref="channel-0"/><archive><complete><checksum type="sha1">aa</checksum><url>l.zip</url></complete><host-os>linux</host-os></archive><archive><complete><checksum type="sha1">bb</checksum><url>w.zip</url></complete><host-os>windows</host-os></archive></remotePackage>"#;
        assert_eq!(super::find(x, "emulator"), Some(("w.zip".into(), "bb".into())));
    }
}
