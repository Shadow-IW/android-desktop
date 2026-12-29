#![cfg_attr(windows, windows_subsystem = "windows")]
mod bundle;
use std::{convert::TryInto, fs, path::PathBuf, process::Command};
const PAYLOAD: &[u8] = include_bytes!(env!("WB_PAYLOAD"));
const CONFIG: &[u8] = include_bytes!("configure.ps1");
const PROVISION: &[u8] = include_bytes!("provision.ps1");
const UNINSTALL: &[u8] = include_bytes!("uninstall.ps1");
const README: &[u8] = include_bytes!("../README.md");
fn unpack() -> Result<Vec<Vec<u8>>, String> {
    let mut src = PAYLOAD;
    let mut files = Vec::new();
    while !src.is_empty() {
        let size =
            u32::from_le_bytes(src.get(..4).ok_or("Invalid archive")?.try_into().unwrap()) as usize;
        let data = src.get(4..4 + size).ok_or("Invalid archive")?;
        src = &src[4 + size..];
        let len =
            u32::from_le_bytes(data.get(..4).ok_or("Invalid file")?.try_into().unwrap()) as usize;
        let mut out = Vec::with_capacity(len);
        let mut pos = 4;
        while out.len() < len {
            let flags = *data.get(pos).ok_or("Invalid flags")?;
            pos += 1;
            for bit in 0..8 {
                if out.len() == len {
                    break;
                }
                if flags & (1 << bit) == 0 {
                    out.push(*data.get(pos).ok_or("Invalid literal")?);
                    pos += 1;
                } else {
                    let d = data.get(pos..pos + 3).ok_or("Invalid match")?;
                    let distance = u16::from_le_bytes([d[0], d[1]]) as usize;
                    let count = d[2] as usize + 3;
                    pos += 3;
                    if distance == 0 || distance > out.len() || out.len() + count > len {
                        return Err("Invalid match".into());
                    }
                    for _ in 0..count {
                        out.push(out[out.len() - distance]);
                    }
                }
            }
        }
        files.push(out);
    }
    if files.len() != 3 {
        return Err("Invalid file count".into());
    }
    Ok(files)
}
// Optional ZIP64 payload appended by assets.py. Stream it to disk to keep
// memory usage bounded for multi-gigabyte Android images.
fn install_assets(root: &std::path::Path) -> Result<(), String> {
    use std::io::{Read, Seek, SeekFrom};
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut file = fs::File::open(exe).map_err(|e| e.to_string())?;
    let length = file.metadata().map_err(|e| e.to_string())?.len();
    if length < 16 {
        return Ok(());
    }
    file.seek(SeekFrom::End(-16)).map_err(|e| e.to_string())?;
    let mut footer = [0u8; 16];
    file.read_exact(&mut footer).map_err(|e| e.to_string())?;
    if &footer[8..] != b"WBDATA01" {
        return Ok(());
    }
    let size = u64::from_le_bytes(footer[..8].try_into().unwrap());
    if size > length - 16 {
        return Err("Invalid asset archive size".into());
    }
    file.seek(SeekFrom::Start(length - 16 - size))
        .map_err(|e| e.to_string())?;
    let temp = std::env::temp_dir().join(format!("android-desktop-{}.zip", std::process::id()));
    let result = (|| -> Result<(), String> {
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        let copied = std::io::copy(&mut file.take(size), &mut out).map_err(|e| e.to_string())?;
        drop(out);
        if copied != size {
            return Err("Incomplete asset archive".into());
        }
        let assets = root.join("assets");
        fs::create_dir_all(&assets).map_err(|e| e.to_string())?;
        let mut command = Command::new("tar.exe");
        command.arg("-xf").arg(&temp).arg("-C").arg(&assets);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let status = command
            .status()
            .map_err(|e| format!("Could not extract assets: {e}"))?;
        if !status.success() {
            return Err("Android assets could not be extracted".into());
        }
        Ok(())
    })();
    let _ = fs::remove_file(temp);
    result
}
fn install() -> Result<PathBuf, String> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA missing")?)
        .join("AndroidDesktop")
        .join("bin");
    let files = unpack()?;
    install_assets(root.parent().ok_or("Invalid install directory")?)?;
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    for (name, data) in [
        "Android Manager.exe",
        "Android Emulator.exe",
        "windowbridge-runtime.exe",
    ]
    .iter()
    .zip(files)
    {
        fs::write(root.join(name), data).map_err(|e| e.to_string())?;
    }
    for (name, data) in [
        ("configure.ps1", CONFIG),
        ("provision.ps1", PROVISION),
        ("README.md", README),
        ("uninstall.ps1", UNINSTALL),
    ] {
        fs::write(root.join(name), data).map_err(|e| e.to_string())?;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let script = r#"
$ErrorActionPreference='Stop'
$shell=New-Object -ComObject WScript.Shell
$dir=Join-Path ([Environment]::GetFolderPath('StartMenu')) 'Programs\Android Desktop'
[IO.Directory]::CreateDirectory($dir) | Out-Null
foreach($name in @('Android Manager','Android Emulator')) {
    $link=$shell.CreateShortcut((Join-Path $dir ($name+'.lnk')))
    $link.TargetPath=Join-Path $env:WB_INSTALL_DIR ($name+'.exe')
    $link.WorkingDirectory=$env:WB_INSTALL_DIR
    $link.Save()
}
$first=$shell.CreateShortcut((Join-Path $dir 'Android First Setup.lnk'))
$first.TargetPath=(Join-Path $env:WB_INSTALL_DIR 'windowbridge-runtime.exe')
$first.Arguments='setup'
$first.Save()
$key='HKCU:\Software\Classes\SystemFileAssociations\.apk\shell\AndroidDesktop'
New-Item -Path $key -Force | Out-Null
(Get-Item -LiteralPath $key).SetValue('', 'Install with Android Manager')
$commandKey=Join-Path $key 'command'
New-Item -Path $commandKey -Force | Out-Null
$command='"'+(Join-Path $env:WB_INSTALL_DIR 'Android Manager.exe')+'" "%1"'
(Get-Item -LiteralPath $commandKey).SetValue('', $command)
$un='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AndroidDesktop'
New-Item -Path $un -Force | Out-Null
Set-ItemProperty $un DisplayName 'Android Desktop'
Set-ItemProperty $un UninstallString ('conhost.exe --headless powershell.exe -NoProfile -ExecutionPolicy Bypass -File "'+(Join-Path $env:WB_INSTALL_DIR 'uninstall.ps1')+'"')
"#;
        let status = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("WB_INSTALL_DIR", &root)
            .creation_flags(0x08000000)
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("Could not create Start menu shortcuts".into());
        }
    }
    Ok(root)
}
#[cfg(windows)]
mod ui {
    use super::*;
    use std::{
        cell::Cell,
        ffi::c_void,
        ptr::{null, null_mut},
    };
    type H = *mut c_void;
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    struct Msg {
        h: H,
        m: u32,
        w: usize,
        l: isize,
        time: u32,
        p: Point,
        private: u32,
    }
    #[repr(C)]
    struct Wc {
        style: u32,
        proc: Option<unsafe extern "system" fn(H, u32, usize, isize) -> isize>,
        extra: i32,
        winextra: i32,
        instance: H,
        icon: H,
        cursor: H,
        bg: H,
        menu: *const u16,
        name: *const u16,
    }
    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(c: *const Wc) -> u16;
        fn CreateWindowExW(
            ex: u32,
            c: *const u16,
            t: *const u16,
            s: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            p: H,
            m: H,
            i: H,
            a: H,
        ) -> H;
        fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
        fn GetMessageW(m: *mut Msg, h: H, a: u32, b: u32) -> i32;
        fn TranslateMessage(m: *const Msg) -> i32;
        fn DispatchMessageW(m: *const Msg) -> isize;
        fn ShowWindow(h: H, n: i32) -> i32;
        fn EnableWindow(h: H, enabled: i32) -> i32;
        fn PostMessageW(h: H, m: u32, w: usize, l: isize) -> i32;
        fn SetWindowTextW(h: H, t: *const u16) -> i32;
        fn GetDlgItem(h: H, id: i32) -> H;
        fn PostQuitMessage(n: i32);
        fn DestroyWindow(h: H) -> i32;
        fn MessageBoxW(h: H, t: *const u16, c: *const u16, f: u32) -> i32;
        fn LoadCursorW(h: H, n: *const u16) -> H;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(n: *const u16) -> H;
    }
    thread_local! {static PAGE:Cell<u8>=const {Cell::new(0)};}
    thread_local! {static BUSY:Cell<bool>=const {Cell::new(false)};}
    #[repr(C)]
    struct BrowseInfo {
        owner: H,
        root: H,
        display: *mut u16,
        title: *const u16,
        flags: u32,
        callback: H,
        data: isize,
        image: i32,
    }
    #[repr(C)]
    struct SaveFile {
        size: u32,
        owner: H,
        instance: H,
        filter: *const u16,
        custom: *mut u16,
        custom_len: u32,
        index: u32,
        file: *mut u16,
        file_len: u32,
        file_title: *mut u16,
        title_len: u32,
        initial: *const u16,
        title: *const u16,
        flags: u32,
        offset: u16,
        extension: u16,
        default_ext: *const u16,
        data: isize,
        hook: H,
        template: *const u16,
        reserved: H,
        reserved2: u32,
        flags_ex: u32,
    }
    #[link(name = "shell32")]
    extern "system" {
        fn SHBrowseForFolderW(info: *mut BrowseInfo) -> H;
        fn SHGetPathFromIDListEx(id: H, path: *mut u16, count: u32, flags: u32) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: H, flags: u32) -> i32;
        fn CoUninitialize();
        fn CoTaskMemFree(ptr: H);
    }
    #[link(name = "comdlg32")]
    extern "system" {
        fn GetSaveFileNameW(info: *mut SaveFile) -> i32;
    }
    unsafe fn bundle_paths(h: H) -> Option<(PathBuf, PathBuf)> {
        let initialized = CoInitializeEx(null_mut(), 2) >= 0;
        let mut display = vec![0u16; 32768];
        let title = wide("Select the prepared Android asset folder");
        let mut browse = BrowseInfo {
            owner: h,
            root: null_mut(),
            display: display.as_mut_ptr(),
            title: title.as_ptr(),
            flags: 0x01 | 0x40,
            callback: null_mut(),
            data: 0,
            image: 0,
        };
        let id = SHBrowseForFolderW(&mut browse);
        let mut path = vec![0u16; 32768];
        let valid = !id.is_null()
            && SHGetPathFromIDListEx(id, path.as_mut_ptr(), path.len() as u32, 0) != 0;
        if !id.is_null() {
            CoTaskMemFree(id);
        }
        if initialized {
            CoUninitialize();
        }
        if !valid {
            return None;
        }
        let end = path.iter().position(|v| *v == 0)?;
        let assets = PathBuf::from(String::from_utf16_lossy(&path[..end]));
        let mut file = vec![0u16; 32768];
        let default = wide("Android-Desktop-Offline.exe");
        file[..default.len()].copy_from_slice(&default);
        let filter = wide("Windows executable\0*.exe\0");
        let title = wide("Save offline installer");
        let ext = wide("exe");
        let mut save: SaveFile = std::mem::zeroed();
        save.size = std::mem::size_of::<SaveFile>() as u32;
        save.owner = h;
        save.filter = filter.as_ptr();
        save.file = file.as_mut_ptr();
        save.file_len = file.len() as u32;
        save.title = title.as_ptr();
        save.default_ext = ext.as_ptr();
        save.flags = 0x800 | 0x8;
        if GetSaveFileNameW(&mut save) == 0 {
            return None;
        }
        let end = file.iter().position(|v| *v == 0)?;
        Some((
            assets,
            PathBuf::from(String::from_utf16_lossy(&file[..end])),
        ))
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    unsafe fn text(h: H, id: i32, s: &str) {
        SetWindowTextW(GetDlgItem(h, id), wide(s).as_ptr());
    }
    unsafe fn control(h: H, class: &str, label: &str, id: usize, x: i32, y: i32, w: i32, hh: i32) {
        CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(label).as_ptr(),
            0x50000000,
            x,
            y,
            w,
            hh,
            h,
            id as H,
            GetModuleHandleW(null()),
            null_mut(),
        );
    }
    unsafe fn page(h: H, p: u8) {
        PAGE.with(|v| v.set(p));
        let (title,body,button)=match p {
            0=>("Welcome to Android Desktop Setup","This setup installs Android Manager and Android Emulator on this computer.","Next >"),
            1=>("Ready to install","The applications will be installed for your Windows account. Android components are downloaded next (several GB).","Install"),
            _=>("Setup complete","Android Manager and Android Emulator are available in the Start menu.","Finish"),
        };
        text(h, 101, title);
        text(h, 102, body);
        text(h, 103, button);
        ShowWindow(GetDlgItem(h, 104), if p == 0 { 5 } else { 0 });
    }
    unsafe extern "system" fn proc(h: H, m: u32, w: usize, l: isize) -> isize {
        match m {
            1 => {
                control(h, "STATIC", "", 101, 24, 24, 460, 28);
                control(h, "STATIC", "", 102, 24, 65, 460, 80);
                control(h, "BUTTON", "", 103, 380, 170, 105, 32);
                control(
                    h,
                    "BUTTON",
                    "Create offline installer",
                    104,
                    24,
                    170,
                    190,
                    32,
                );
                page(h, 0);
                0
            }
            0x111 if w & 0xffff == 104 => {
                if let Some((assets, output)) = bundle_paths(h) {
                    BUSY.with(|b| b.set(true));
                    EnableWindow(GetDlgItem(h, 103), 0);
                    EnableWindow(GetDlgItem(h, 104), 0);
                    text(h, 102, "Creating the offline installer. Please wait.");
                    let window = h as usize;
                    std::thread::spawn(move || {
                        let result = Box::new(bundle::create(&assets, &output));
                        let ptr = Box::into_raw(result);
                        if PostMessageW(window as H, 0x8001, 0, ptr as isize) == 0 {
                            drop(Box::from_raw(ptr));
                        }
                    });
                }
                0
            }
            0x8002 => {
                let result = *Box::from_raw(l as *mut Result<(), String>);
                BUSY.with(|b| b.set(false));
                EnableWindow(GetDlgItem(h, 103), 1);
                match result {
                    Ok(()) => {
                        page(h, 2);
                        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                            use std::os::windows::process::CommandExt;
                            let runtime = PathBuf::from(local).join("AndroidDesktop").join("bin").join("windowbridge-runtime.exe");
                            let _ = Command::new(runtime).arg("setup").spawn();
                        }
                    }
                    Err(e) => {
                        page(h, 1);
                        MessageBoxW(h, wide(&e).as_ptr(), wide("Setup failed").as_ptr(), 0x10);
                    }
                }
                0
            }
            0x8001 => {
                let result = *Box::from_raw(l as *mut Result<(), String>);
                BUSY.with(|b| b.set(false));
                EnableWindow(GetDlgItem(h, 103), 1);
                EnableWindow(GetDlgItem(h, 104), 1);
                page(h, 0);
                let message = match &result {
                    Ok(()) => "Offline installer created.".to_string(),
                    Err(e) => format!("Could not create offline installer: {e}"),
                };
                MessageBoxW(
                    h,
                    wide(&message).as_ptr(),
                    wide("Android Desktop Setup").as_ptr(),
                    if result.is_ok() { 0x40 } else { 0x10 },
                );
                0
            }
            0x10 if BUSY.with(Cell::get) => 0,
            0x111 if w & 0xffff == 103 => {
                match PAGE.with(Cell::get) {
                    0 => page(h, 1),
                    1 => {
                        BUSY.with(|b| b.set(true));
                        EnableWindow(GetDlgItem(h, 103), 0);
                        text(h, 102, "Installing. Please wait.");
                        let window = h as usize;
                        std::thread::spawn(move || {
                            let ptr = Box::into_raw(Box::new(install().map(|_| ())));
                            if PostMessageW(window as H, 0x8002, 0, ptr as isize) == 0 {
                                drop(Box::from_raw(ptr));
                            }
                        });
                    }
                    _ => {
                        DestroyWindow(h);
                    }
                }
                0
            }
            2 => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
    pub unsafe fn run() {
        let inst = GetModuleHandleW(null());
        let name = wide("AndroidDesktopSetup");
        let c = Wc {
            style: 0,
            proc: Some(proc),
            extra: 0,
            winextra: 0,
            instance: inst,
            icon: null_mut(),
            cursor: LoadCursorW(null_mut(), 32512usize as *const u16),
            bg: 6usize as H,
            menu: null(),
            name: name.as_ptr(),
        };
        RegisterClassW(&c);
        let h = CreateWindowExW(
            0,
            name.as_ptr(),
            wide("Android Desktop Setup").as_ptr(),
            0x00ca0000,
            200,
            150,
            525,
            260,
            null_mut(),
            null_mut(),
            inst,
            null_mut(),
        );
        ShowWindow(h, 5);
        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|a| a == "--bundle") {
        let result = if args.len() == 4 {
            bundle::create(
                std::path::Path::new(&args[2]),
                std::path::Path::new(&args[3]),
            )
        } else {
            Err("Use --bundle <asset-directory> <new-installer.exe>".into())
        };
        let message = match &result {
            Ok(()) => "Offline installer created.".to_string(),
            Err(e) => format!("Could not create offline installer: {e}"),
        };
        #[cfg(windows)]
        unsafe {
            #[link(name = "user32")]
            extern "system" {
                fn MessageBoxW(
                    h: *mut std::ffi::c_void,
                    text: *const u16,
                    title: *const u16,
                    flags: u32,
                ) -> i32;
            }
            let text: Vec<u16> = message.encode_utf16().chain(Some(0)).collect();
            let title: Vec<u16> = "Android Desktop Setup"
                .encode_utf16()
                .chain(Some(0))
                .collect();
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                if result.is_ok() { 0x40 } else { 0x10 },
            );
        }
        #[cfg(not(windows))]
        eprintln!("{message}");
        if result.is_err() {
            std::process::exit(1);
        }
        return;
    }
    #[cfg(windows)]
    unsafe {
        ui::run();
    }
    #[cfg(not(windows))]
    {
        let _ = install as fn() -> Result<PathBuf, String>;
    }
}
