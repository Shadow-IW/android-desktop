#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[cfg(any(windows, test))]
mod controls;
#[cfg(windows)]
mod input;
#[cfg(not(windows))]
fn main() {
    eprintln!("WindowBridge requires Windows.");
}

#[cfg(windows)]
mod app {
    use std::{
        cell::RefCell,
        collections::HashMap,
        ffi::c_void,
        fs,
        io::Write,
        path::PathBuf,
        process::{Command, Stdio},
        ptr::{null, null_mut},
        sync::mpsc,
    };
    type H = *mut c_void;
    type W = usize;
    type L = isize;
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    struct Msg {
        hwnd: H,
        message: u32,
        w: W,
        l: L,
        time: u32,
        pt: Point,
        private: u32,
    }
    #[repr(C)]
    struct Wc {
        style: u32,
        proc: Option<unsafe extern "system" fn(H, u32, W, L) -> L>,
        extra: i32,
        wndextra: i32,
        instance: H,
        icon: H,
        cursor: H,
        bg: H,
        menu: *const u16,
        name: *const u16,
    }
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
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
        fn DefWindowProcW(h: H, m: u32, w: W, l: L) -> L;
        fn GetMessageW(m: *mut Msg, h: H, a: u32, b: u32) -> i32;
        fn TranslateMessage(m: *const Msg) -> i32;
        fn DispatchMessageW(m: *const Msg) -> L;
        fn PostQuitMessage(n: i32);
        fn ShowWindow(h: H, n: i32) -> i32;
        fn SetWindowTextW(h: H, t: *const u16) -> i32;
        fn GetWindowTextW(h: H, t: *mut u16, n: i32) -> i32;
        fn SendMessageW(h: H, m: u32, w: W, l: L) -> L;
        fn MoveWindow(h: H, x: i32, y: i32, w: i32, hh: i32, r: i32) -> i32;
        fn GetClientRect(h: H, r: *mut Rect) -> i32;
        fn MessageBoxW(h: H, t: *const u16, c: *const u16, f: u32) -> i32;
        fn LoadCursorW(h: H, n: *const u16) -> H;
        fn GetAncestor(h: H, flags: u32) -> H;
        fn GetFocus() -> H;
        fn SetFocus(h: H) -> H;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(n: *const u16) -> H;
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            key: H,
            sub: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            size: *mut u32,
        ) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateSolidBrush(color: u32) -> H;
        fn SetTextColor(dc: H, color: u32) -> u32;
        fn SetBkColor(dc: H, color: u32) -> u32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetDlgItem(h: H, id: i32) -> H;
        fn InvalidateRect(h: H, r: *const Rect, erase: i32) -> i32;
        fn SetTimer(h: H, id: usize, interval: u32, callback: H) -> usize;
        fn FillRect(dc: H, r: *const Rect, brush: H) -> i32;
    }
    #[derive(Clone, Copy)]
    struct Prefs {
        arabic: bool,
        theme: u8,
    }
    thread_local! { static PREF:RefCell<Prefs>=const {RefCell::new(Prefs{arabic:false,theme:0})};
    static BRUSH:RefCell<Option<H>>=const {RefCell::new(None)}; }
    fn prefs() -> Prefs {
        PREF.with(|p| *p.borrow())
    }
    fn dark() -> bool {
        let p = prefs();
        if p.theme != 0 {
            return p.theme == 2;
        }
        let mut value = 1u32;
        let mut size = 4u32;
        unsafe {
            RegGetValueW(
                0x80000001usize as H,
                wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").as_ptr(),
                wide("AppsUseLightTheme").as_ptr(),
                0x10,
                null_mut(),
                &mut value as *mut _ as H,
                &mut size,
            ) == 0
                && value == 0
        }
    }
    fn tr(en: &'static str, ar: &'static str) -> &'static str {
        if prefs().arabic {
            ar
        } else {
            en
        }
    }
    fn load_prefs() {
        if let Ok(t) = fs::read_to_string(base().join("appearance.txt")) {
            let mut it = t.split_whitespace();
            let p = Prefs {
                arabic: it.next() == Some("ar"),
                theme: it
                    .next()
                    .and_then(|v| v.parse::<u8>().ok())
                    .filter(|v| *v <= 2)
                    .unwrap_or(0),
            };
            PREF.with(|v| *v.borrow_mut() = p);
        }
    }
    fn save_prefs() {
        let p = prefs();
        let _ = fs::create_dir_all(base());
        let _ = fs::write(
            base().join("appearance.txt"),
            format!("{} {}", if p.arabic { "ar" } else { "en" }, p.theme),
        );
    }
    unsafe fn colors(m: u32, dc: H) -> Option<L> {
        if !(0x0132..=0x0138).contains(&m) || !dark() {
            return None;
        }
        if (0x0132..=0x0138).contains(&m) {
            SetTextColor(dc, 0x00eeeeee);
            SetBkColor(dc, 0x00282828);
            return Some(BRUSH.with(|b| {
                let mut b = b.borrow_mut();
                *b.get_or_insert_with(|| CreateSolidBrush(0x00282828)) as L
            }));
        }
        None
    }
    unsafe fn translate(h: H) {
        for (id, en, ar) in [
            (301, "Apps", "التطبيقات"),
            (102, "Add APK", "إضافة APK"),
            (103, "Game Mode", "وضع الألعاب"),
            (105, "Save mapping", "حفظ الأزرار"),
            (104, "Save runtime", "حفظ المحرك"),
            (106, "Open App", "فتح التطبيق"),
            (107, "Open Full Emulator", "فتح المحاكي الكامل"),
            (108, "Uninstall", "إزالة التطبيق"),
            (300, "Settings", "الإعدادات"),
            (302, "Runtime executable path", "مسار المحرك"),
        ] {
            let c = GetDlgItem(h, id);
            if !c.is_null() {
                set(c, tr(en, ar));
            }
        }
        InvalidateRect(h, null(), 1);
    }
    thread_local! {static MAIN:RefCell<H>=const {RefCell::new(null_mut())};}
    unsafe fn settings_labels(h: H) {
        let p = prefs();
        set(GetDlgItem(h, 401), tr("Language", "اللغة"));
        set(
            GetDlgItem(h, 402),
            if p.arabic {
                "العربية"
            } else {
                "English"
            },
        );
        set(GetDlgItem(h, 403), tr("Appearance", "المظهر"));
        let names = if p.arabic {
            ["حسب النظام", "فاتح", "داكن"]
        } else {
            ["System", "Light", "Dark"]
        };
        set(GetDlgItem(h, 404), names[p.theme as usize]);
        InvalidateRect(h, null(), 1);
    }
    unsafe extern "system" fn settings_proc(h: H, m: u32, w: W, l: L) -> L {
        if let Some(v) = colors(m, w as H) {
            return v;
        }
        match m {
            1 => {
                ctl(h, "STATIC", "", 0, 401, 20, 20, 160, 25);
                ctl(h, "BUTTON", "", 0, 402, 190, 18, 180, 30);
                ctl(h, "STATIC", "", 0, 403, 20, 65, 160, 25);
                ctl(h, "BUTTON", "", 0, 404, 190, 63, 180, 30);
                settings_labels(h);
                0
            }
            0x111 => {
                match w & 0xffff {
                    402 => PREF.with(|p| {
                        let mut p = p.borrow_mut();
                        p.arabic = !p.arabic;
                    }),
                    404 => PREF.with(|p| {
                        let mut p = p.borrow_mut();
                        p.theme = (p.theme + 1) % 3;
                    }),
                    _ => return 0,
                }
                save_prefs();
                settings_labels(h);
                MAIN.with(|v| translate(*v.borrow()));
                0
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
    #[repr(C)]
    struct OpenFile {
        size: u32,
        owner: H,
        instance: H,
        filter: *const u16,
        custom: *mut u16,
        custom_len: u32,
        index: u32,
        file: *mut u16,
        file_len: u32,
        title_file: *mut u16,
        title_len: u32,
        initial: *const u16,
        title: *const u16,
        flags: u32,
        offset: u16,
        extension: u16,
        default_ext: *const u16,
        custom_data: isize,
        hook: H,
        template: *const u16,
        reserved: H,
        reserved2: u32,
        flags_ex: u32,
    }
    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(info: *mut OpenFile) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn DragAcceptFiles(h: H, accept: i32);
        fn DragQueryFileW(drop: H, index: u32, buffer: *mut u16, count: u32) -> u32;
        fn DragFinish(drop: H);
    }
    unsafe fn pick_apk(owner: H) -> Option<String> {
        let mut buffer = vec![0u16; 32768];
        let filter = wide("Android APK\0*.apk\0All files\0*.*\0");
        let mut info: OpenFile = std::mem::zeroed();
        info.size = std::mem::size_of::<OpenFile>() as u32;
        info.owner = owner;
        info.filter = filter.as_ptr();
        info.file = buffer.as_mut_ptr();
        info.file_len = buffer.len() as u32;
        info.flags = 0x1000 | 0x800 | 0x8;
        // Keep the title buffer alive until the dialog returns.
        let title = wide("Select APK");
        info.title = title.as_ptr();
        if GetOpenFileNameW(&mut info) == 0 {
            return None;
        }
        let len = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..len]))
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    unsafe fn read(h: H) -> String {
        let mut b = vec![0u16; 32768];
        let n = GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32);
        String::from_utf16_lossy(&b[..n as usize])
    }
    unsafe fn set(h: H, s: &str) {
        SetWindowTextW(h, wide(s).as_ptr());
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateFontW(a: i32, b: i32, c: i32, d: i32, e: i32, f: u32, g: u32, h: u32, i: u32, j: u32, k: u32, l: u32, m: u32, n: *const u16) -> H;
    }
    #[link(name = "user32")]
    extern "system" {
        #[link_name = "SendMessageW"]
        fn set_font(h: H, m: u32, w: usize, l: isize) -> isize;
    }
    unsafe fn ui_font() -> H {
        static FONT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        *FONT.get_or_init(|| unsafe { CreateFontW(-15, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr()) as usize }) as H
    }
    unsafe fn ctl(
        p: H,
        c: &str,
        t: &str,
        style: u32,
        id: usize,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> H {
        let control = CreateWindowExW(
            0,
            wide(c).as_ptr(),
            wide(t).as_ptr(),
            0x50000000 | style,
            x,
            y,
            w,
            h,
            p,
            id as H,
            GetModuleHandleW(null()),
            null_mut(),
        );
        set_font(control, 0x30, ui_font() as usize, 1);
        control
    }
    #[derive(Clone)]
    struct Entry {
        path: String,
        game: bool,
        mapping: String,
    }
    #[derive(Clone)]
    struct State {
        apps: Vec<Entry>,
        runtime: String,
        list: H,
        path: H,
        runtime_edit: H,
        game: H,
        mapping: H,
        selected: Option<usize>,
    }
    thread_local! { static STATE:RefCell<Option<State>>=const { RefCell::new(None) }; }
    fn state() -> Option<State> {
        STATE.with(|s| s.borrow().clone())
    }
    fn update(f: impl FnOnce(&mut State)) {
        STATE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                f(s);
            }
        });
    }
    struct Session {
        input: mpsc::Sender<super::input::Touch>,
        keys: HashMap<usize, super::controls::Binding>,
        focus: H,
        app_index: usize,
        active: HashMap<usize, ActiveTouch>,
    }
    struct ActiveTouch {
        start: (u16, u16),
        end: Option<(u16, u16)>,
        current: (u16, u16),
        began: std::time::Instant,
    }
    impl ActiveTouch {
        fn release(&self) -> super::input::Touch {
            if self.start == self.current {
                super::input::Touch::Up(self.start.0, self.start.1)
            } else {
                super::input::Touch::Release(
                    self.start.0,
                    self.start.1,
                    self.current.0,
                    self.current.1,
                )
            }
        }
    }
    impl Session {
        fn release(&mut self) {
            for (_, touch) in self.active.drain() {
                let _ = self.input.send(touch.release());
            }
        }
        fn advance(&mut self) {
            for touch in self.active.values_mut() {
                let Some(end) = touch.end else {
                    continue;
                };
                let elapsed = touch.began.elapsed().as_millis().min(250) as i32;
                let interpolate =
                    |a: u16, b: u16| (a as i32 + (b as i32 - a as i32) * elapsed / 250) as u16;
                let next = (
                    interpolate(touch.start.0, end.0),
                    interpolate(touch.start.1, end.1),
                );
                if next != touch.current {
                    touch.current = next;
                    let _ = self.input.send(super::input::Touch::Move(
                        touch.start.0,
                        touch.start.1,
                        next.0,
                        next.1,
                    ));
                }
            }
        }
    }
    impl Drop for Session {
        fn drop(&mut self) {
            self.release();
        }
    }
    thread_local! { static SESSIONS:RefCell<HashMap<usize,Session>>=RefCell::new(HashMap::new()); }
    use super::controls::parse_keys;
    unsafe fn forward_key(msg: &Msg) -> bool {
        if msg.message != 0x100 && msg.message != 0x101 {
            return false;
        }
        let root = GetAncestor(msg.hwnd, 2) as usize;
        SESSIONS.with(|sessions| {
            let mut sessions = sessions.borrow_mut();
            let Some(s) = sessions.get_mut(&root) else {
                return false;
            };
            if GetFocus() != s.focus {
                s.release();
                return false;
            }
            let Some(binding) = s.keys.get(&msg.w).copied() else {
                return false;
            };
            if msg.message == 0x101 {
                if let Some(touch) = s.active.remove(&msg.w) {
                    let _ = s.input.send(touch.release());
                }
            } else if !s.active.contains_key(&msg.w) && (msg.l as usize & (1 << 30)) == 0 {
                let (x, y) = binding.start;
                if s.input.send(super::input::Touch::Down(x, y)).is_ok() {
                    s.active.insert(
                        msg.w,
                        ActiveTouch {
                            start: binding.start,
                            end: binding.end,
                            current: binding.start,
                            began: std::time::Instant::now(),
                        },
                    );
                }
            }
            true
        })
    }
    fn base() -> PathBuf {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into()))
            .join("WindowBridge")
    }
    fn clean(s: &str) -> String {
        s.replace(['\n', '\r', '\t'], " ")
    }
    unsafe fn save() {
        if let Some(s) = state().as_ref() {
            let mut t = format!("R\t{}\n", clean(&s.runtime));
            for a in &s.apps {
                t += &format!(
                    "A\t{}\t{}\t{}\n",
                    if a.game { 1 } else { 0 },
                    clean(&a.path),
                    clean(&a.mapping)
                );
            }
            let _ = fs::create_dir_all(base());
            let _ = fs::write(base().join("settings.tsv"), t);
        }
    }
    fn load() -> (String, Vec<Entry>) {
        let mut r = String::new();
        let mut a = Vec::new();
        if let Ok(t) = fs::read_to_string(base().join("settings.tsv")) {
            for line in t.lines() {
                let p: Vec<_> = line.split('\t').collect();
                match p.as_slice() {
                    ["R", v] => r = v.to_string(),
                    ["A", g, p, m] => a.push(Entry {
                        path: p.to_string(),
                        game: *g == "1",
                        mapping: m.to_string(),
                    }),
                    _ => (),
                }
            }
        }
        (r, a)
    }
    unsafe fn refresh() {
        if let Some(s) = state().as_ref() {
            SendMessageW(s.list, 0x184, 0, 0);
            for a in &s.apps {
                let n = if let Some(p) = a.path.strip_prefix("pkg:") {
                    p.to_string()
                } else {
                    std::path::Path::new(&a.path)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                };
                let label = wide(&format!(
                    "{}   |   Game Mode: {}",
                    n,
                    if a.game { "ON" } else { "OFF" }
                ));
                SendMessageW(s.list, 0x180, 0, label.as_ptr() as L);
            }
        }
    }
    unsafe fn notice(h: H, t: &str) {
        MessageBoxW(h, wide(t).as_ptr(), wide("WindowBridge").as_ptr(), 0);
    }
    unsafe fn launch(h: H, full: bool, host: Option<H>, focus: Option<H>) {
        if let Some(s) = state().as_ref() {
            let r = read(s.runtime_edit);
            if !std::path::Path::new(&r).is_file() {
                notice(h, "Choose a compatible runtime executable first.");
                return;
            }
            let mut c = Command::new(r);
            let mut keys = None;
            if full {
                c.arg("full");
            } else {
                let Some(i) = s.selected else {
                    notice(h, "Select an app first.");
                    return;
                };
                let a = &s.apps[i];
                if !a.path.starts_with("pkg:") && !std::path::Path::new(&a.path).is_file() {
                    notice(h, "APK file was not found.");
                    return;
                }
                c.arg("launch").arg("--apk").arg(&a.path);
                if a.game {
                    match parse_keys(&a.mapping) {
                        Ok(k) => keys = Some(k),
                        Err(e) => {
                            notice(h, &e);
                            return;
                        }
                    }
                    c.arg("--game-mode")
                        .arg("--input-pipe")
                        .stdin(Stdio::piped());
                }
                if let Some(host) = host {
                    c.arg("--host-window").arg(format!("{}", host as usize));
                }
            }
            match c.spawn() {
                Ok(mut child) => {
                    if let (Some(host), Some(focus), Some(keys), Some(input)) =
                        (host, focus, keys, child.stdin.take())
                    {
                        let (tx, rx) = mpsc::channel::<super::input::Touch>();
                        std::thread::spawn(move || {
                            let mut input = input;
                            for event in rx {
                                if writeln!(input, "{event}").is_err() {
                                    break;
                                }
                                let _ = input.flush();
                            }
                        });
                        SESSIONS.with(|ss| {
                            ss.borrow_mut().insert(
                                host as usize,
                                Session {
                                    input: tx,
                                    keys,
                                    focus,
                                    app_index: s.selected.unwrap_or(0),
                                    active: HashMap::new(),
                                },
                            );
                        });
                        SetFocus(focus);
                    }
                }
                Err(e) => notice(h, &format!("Could not start runtime: {e}")),
            }
        }
    }
    enum Job {
        List(Result<String, String>),
        Install(Result<String, String>),
        Uninstall(Result<String, String>),
    }

    // The receiver is kept on the UI thread.
    thread_local! {static QUEUE:RefCell<(std::sync::mpsc::Sender<Job>,std::sync::mpsc::Receiver<Job>)>=RefCell::new(std::sync::mpsc::channel());}
    fn background(runtime: String, apk: Option<String>) {
        let tx = QUEUE.with(|q| q.borrow().0.clone());
        std::thread::spawn(move || {
            use std::os::windows::process::CommandExt;
            let mut c = Command::new(runtime);
            c.creation_flags(0x08000000);
            if let Some(apk) = apk {
                let result = c
                    .arg("install")
                    .arg(apk)
                    .output()
                    .map_err(|e| e.to_string())
                    .and_then(|o| {
                        if o.status.success() {
                            Ok(String::new())
                        } else {
                            Err(String::from_utf8_lossy(&o.stderr).into_owned())
                        }
                    });
                let _ = tx.send(Job::Install(result));
            } else {
                let result = c
                    .arg("list")
                    .output()
                    .map_err(|e| e.to_string())
                    .and_then(|o| {
                        if o.status.success() {
                            Ok(String::from_utf8_lossy(&o.stdout).into_owned())
                        } else {
                            Err(String::new())
                        }
                    });
                let _ = tx.send(Job::List(result));
            }
        });
    }
    fn valid_pkg(p: &str) -> bool {
        p.contains('.')
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
    }
    fn uninstall(runtime: String, package: String) {
        let tx = QUEUE.with(|q| q.borrow().0.clone());
        std::thread::spawn(move || {
            use std::os::windows::process::CommandExt;
            let result = Command::new(runtime)
                .creation_flags(0x08000000)
                .args(["uninstall", &package])
                .output()
                .map_err(|e| e.to_string())
                .and_then(|o| {
                    if o.status.success() {
                        Ok(package)
                    } else {
                        Err(String::from_utf8_lossy(&o.stderr).into_owned())
                    }
                });
            let _ = tx.send(Job::Uninstall(result));
        });
    }
    thread_local! {static LIST_BUSY:RefCell<bool>=const {RefCell::new(false)};}
    unsafe fn sync_jobs(h: H) {
        let jobs = QUEUE.with(|q| q.borrow().1.try_iter().collect::<Vec<_>>());
        for job in jobs {
            match job {
                Job::Uninstall(result) => match result {
                    Ok(package) => {
                        update(|s| {
                            s.apps.retain(|a| a.path != format!("pkg:{package}"));
                            s.selected = None;
                        });
                        if let Some(s) = state() {
                            SendMessageW(s.game, 0x00f1, 0, 0);
                            set(s.mapping, "");
                            background(read(s.runtime_edit), None);
                        }
                        refresh();
                        save();
                    }
                    Err(e) => notice(h, &format!("{} {e}", tr("Uninstall failed.", "تعذرت إزالة التطبيق."))),
                },
                Job::List(result) => {
                    LIST_BUSY.with(|b| *b.borrow_mut() = false);
                    if let Ok(output) = result {
                        let mut packages = output
                            .lines()
                            .filter_map(|l| l.trim().strip_prefix("package:"))
                            .filter(|p| valid_pkg(p))
                            .map(str::to_string)
                            .collect::<Vec<_>>();
                        packages.sort();
                        packages.dedup();
                        if let Some(s) = state() {
                            let previous = s
                                .selected
                                .and_then(|i| s.apps.get(i))
                                .map(|a| a.path.clone());
                            let mut apps = s
                                .apps
                                .iter()
                                .filter(|a| {
                                    !a.path.starts_with("pkg:")
                                        || packages.iter().any(|p| a.path == format!("pkg:{p}"))
                                })
                                .cloned()
                                .collect::<Vec<_>>();
                            for p in packages {
                                let path = format!("pkg:{p}");
                                if !apps.iter().any(|a| a.path == path) {
                                    apps.push(Entry {
                                        path,
                                        game: false,
                                        mapping: String::new(),
                                    });
                                }
                            }
                            let selected =
                                previous.and_then(|p| apps.iter().position(|a| a.path == p));
                            if apps.iter().map(|a| &a.path).collect::<Vec<_>>()
                                != s.apps.iter().map(|a| &a.path).collect::<Vec<_>>()
                            {
                                update(|v| {
                                    v.apps = apps;
                                    v.selected = selected;
                                });
                                refresh();
                                save();
                                if let Some(i) = selected {
                                    SendMessageW(s.list, 0x186, i, 0);
                                }
                            }
                        }
                    }
                }
                Job::Install(result) => match result {
                    Ok(_) => {
                        if let Some(s) = state() {
                            background(read(s.runtime_edit), None);
                        }
                        notice(
                            h,
                            tr("APK installed successfully.", "تم تثبيت التطبيق بنجاح."),
                        );
                    }
                    Err(e) => notice(h, &format!("APK installation failed: {e}")),
                },
            }
        }
    }
    unsafe extern "system" fn proc(h: H, m: u32, w: W, l: L) -> L {
        if let Some(v) = colors(m, w as H) {
            return v;
        }
        if m == 0x233 {
            let drop = w as H;
            let count = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
            if let Some(s) = state() {
                for i in 0..count {
                    let len = DragQueryFileW(drop, i, null_mut(), 0);
                    let mut buf = vec![0u16; len as usize + 1];
                    DragQueryFileW(drop, i, buf.as_mut_ptr(), buf.len() as u32);
                    let path = String::from_utf16_lossy(&buf[..len as usize]);
                    if path.to_lowercase().ends_with(".apk") {
                        background(read(s.runtime_edit), Some(path));
                    }
                }
            }
            DragFinish(drop);
            return 0;
        }
        if m == 0x113 {
            sync_jobs(h);
            let busy = LIST_BUSY.with(|b| {
                let mut b = b.borrow_mut();
                if *b {
                    true
                } else {
                    *b = true;
                    false
                }
            });
            if !busy {
                if let Some(s) = state() {
                    background(read(s.runtime_edit), None);
                }
            }
            return 0;
        }
        if m == 0x14 && dark() {
            let mut r = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetClientRect(h, &mut r);
            let brush = BRUSH.with(|b| {
                let mut b = b.borrow_mut();
                *b.get_or_insert_with(|| CreateSolidBrush(0x00282828))
            });
            FillRect(w as H, &r, brush);
            return 1;
        }
        match m {
            0x0002 => {
                PostQuitMessage(0);
                return 0;
            }
            0x0111 => {
                let id = w & 0xffff;
                let code = (w >> 16) & 0xffff;
                if let Some(s) = state() {
                    match id {
                        101 if code == 1 => {
                            let i = SendMessageW(s.list, 0x188, 0, 0);
                            let selected = if i >= 0 { Some(i as usize) } else { None };
                            update(|v| v.selected = selected);
                            if let Some(a) = selected.and_then(|i| s.apps.get(i)) {
                                SendMessageW(s.game, 0x00f1, if a.game { 1 } else { 0 }, 0);
                                set(s.mapping, &a.mapping);
                            }
                        }
                        300 => {
                            let win = CreateWindowExW(
                                0,
                                wide("WBSettings").as_ptr(),
                                wide(tr("Settings", "الإعدادات")).as_ptr(),
                                0x00ca0000,
                                180,
                                140,
                                420,
                                175,
                                h,
                                null_mut(),
                                GetModuleHandleW(null()),
                                null_mut(),
                            );
                            ShowWindow(win, 5);
                        }
                        108 => {
                            let package = s.selected.and_then(|i| s.apps.get(i))
                                .and_then(|a| a.path.strip_prefix("pkg:"));
                            if let Some(package) = package.filter(|p| valid_pkg(p)) {
                                let prompt = format!("{}\n{package}", tr(
                                    "Uninstall this app and remove its data?",
                                    "هل تريد إزالة التطبيق وحذف بياناته؟"
                                ));
                                if MessageBoxW(h, wide(&prompt).as_ptr(), wide("Android Manager").as_ptr(), 0x24) == 6 {
                                    uninstall(read(s.runtime_edit), package.to_string());
                                }
                            } else {
                                notice(h, tr("Select an installed app first.", "اختر تطبيقاً مثبتاً أولاً."));
                            }
                        }
                        102 => {
                            let p = match pick_apk(h) {
                                Some(p) => p,
                                None => return 0,
                            };
                            set(s.path, &p);
                            if !p.to_lowercase().ends_with(".apk")
                                || !std::path::Path::new(&p).is_file()
                            {
                                notice(h, "Enter the path to an existing APK file.");
                            } else {
                                background(read(s.runtime_edit), Some(p));
                            }
                        }
                        103 => {
                            if let Some(i) = s.selected {
                                let game = SendMessageW(s.game, 0x00f0, 0, 0) == 1;
                                update(|v| {
                                    if let Some(a) = v.apps.get_mut(i) {
                                        a.game = game;
                                    }
                                });
                                refresh();
                                SendMessageW(s.list, 0x186, i, 0);
                                save();
                            }
                        }
                        104 => {
                            let r = read(s.runtime_edit);
                            update(|v| v.runtime = r);
                            save();
                        }
                        105 => {
                            if let Some(i) = s.selected {
                                let m = read(s.mapping);
                                if let Err(e) = parse_keys(&m) {
                                    notice(h, &e);
                                } else {
                                    update(|v| {
                                        if let Some(a) = v.apps.get_mut(i) {
                                            a.mapping = m;
                                        }
                                    });
                                    save();
                                }
                            }
                        }
                        106 => {
                            if let Some(a) = s.selected.and_then(|i| s.apps.get(i)) {
                                let game = a.game;
                                let host = CreateWindowExW(
                                    0,
                                    wide("WBGame").as_ptr(),
                                    wide("Android app").as_ptr(),
                                    0x00cf0000,
                                    150,
                                    120,
                                    900,
                                    600,
                                    null_mut(),
                                    null_mut(),
                                    GetModuleHandleW(null()),
                                    null_mut(),
                                );
                                if !host.is_null() {
                                    let mut focus = None;
                                    if game {
                                        focus = Some(ctl(
                                            host,
                                            "BUTTON",
                                            "Game controls",
                                            0,
                                            204,
                                            8,
                                            8,
                                            135,
                                            28,
                                        ));
                                        ctl(host, "BUTTON", "<<", 0, 201, 800, 8, 62, 28);
                                        let panel = ctl(
                                            host,
                                            "STATIC",
                                            "Key mapping\r\nW=120,480;A=80,520",
                                            0,
                                            203,
                                            640,
                                            44,
                                            235,
                                            45,
                                        );
                                        let edit = ctl(
                                            host, "EDIT", &a.mapping, 0x00800000, 205, 640, 94,
                                            230, 26,
                                        );
                                        let apply = ctl(
                                            host,
                                            "BUTTON",
                                            "Apply mapping",
                                            0,
                                            206,
                                            640,
                                            125,
                                            130,
                                            28,
                                        );
                                        let status =
                                            ctl(host, "STATIC", "", 0, 207, 640, 160, 230, 40);
                                        for c in [panel, edit, apply, status] {
                                            ShowWindow(c, 0);
                                        }
                                    }
                                    for (id, label, _) in TOOLS {
                                        // Screen capture reads the primary display, used by Game Mode.
                                        if game || id != 215 {
                                            ctl(host, "BUTTON", label, 0, id, 0, 0, 48, 38);
                                        }
                                    }
                                    layout(host);
                                    ShowWindow(host, 5);
                                    launch(h, false, Some(host), focus);
                                }
                            } else {
                                notice(h, "Select an app first.");
                            }
                        }
                        107 => {
                            launch(h, true, None, None);
                        }
                        _ => (),
                    }
                }
                return 0;
            }
            _ => (),
        }
        DefWindowProcW(h, m, w, l)
    }
    // id, label, Android key code (0 = screenshot)
    const TOOLS: [(usize, &str, u16); 6] = [
        (210, "Back", 4), (211, "Home", 3), (212, "Apps", 187),
        (213, "Vol+", 24), (214, "Vol-", 25), (215, "Shot", 0),
    ];
    fn tool(code: u16) {
        let runtime = state().map(|s| s.runtime).unwrap_or_default();
        std::thread::spawn(move || {
            use std::os::windows::process::CommandExt;
            let mut c = Command::new(runtime);
            c.creation_flags(0x08000000);
            if code == 0 {
                c.arg("screenshot");
            } else {
                c.arg("key").arg(code.to_string());
            }
            let _ = c.status();
        });
    }
    unsafe fn layout(h: H) {
        let mut r = Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetClientRect(h, &mut r);
        let x = (r.right - 293).max(0);
        for (i, (id, _, _)) in TOOLS.iter().enumerate() {
            let c = GetDlgItem(h, *id as i32);
            if !c.is_null() {
                MoveWindow(c, (r.right - 52).max(0), 44 + i as i32 * 44, 48, 38, 1);
            }
        }
        for (id, px, y, w, hh) in [
            (201, (r.right - 70).max(0), 8, 62, 28),
            (203, x + 8, 44, 230, 45),
            (205, x + 8, 94, 230, 26),
            (206, x + 8, 125, 130, 28),
            (207, x + 8, 160, 230, 40),
        ] {
            let c = GetDlgItem(h, id);
            if !c.is_null() {
                MoveWindow(c, px, y, w, hh, 1);
            }
        }
    }
    unsafe extern "system" fn gameproc(h: H, m: u32, w: W, l: L) -> L {
        match m {
            1 => {
                SetTimer(h, 2, 20, null_mut());
                ctl(
                    h,
                    "STATIC",
                    "Waiting for Android runtime",
                    0,
                    202,
                    16,
                    45,
                    300,
                    24,
                );
                0
            }
            0x113 => {
                SESSIONS.with(|ss| {
                    if let Some(session) = ss.borrow_mut().get_mut(&(h as usize)) {
                        if GetFocus() != session.focus {
                            session.release();
                        } else {
                            session.advance();
                        }
                    }
                });
                0
            }
            5 => {
                layout(h);
                0
            }
            0x0111 if (210..=215).contains(&(w & 0xffff)) => {
                if let Some((_, _, code)) = TOOLS.iter().find(|t| t.0 == w & 0xffff) {
                    tool(*code);
                }
                let game = GetDlgItem(h, 204);
                if !game.is_null() {
                    SetFocus(game);
                }
                0
            }
            0x0111 if w & 0xffff == 201 => {
                let b = GetDlgItem(h, 201);
                let open = read(b) == "<<";
                for id in [203, 205, 206, 207] {
                    let c = GetDlgItem(h, id);
                    if !c.is_null() {
                        ShowWindow(c, if open { 5 } else { 0 });
                    }
                }
                set(b, if open { ">>" } else { "<<" });
                layout(h);
                0
            }
            0x0111 if w & 0xffff == 204 => {
                SetFocus(GetDlgItem(h, 204));
                0
            }
            0x0111 if w & 0xffff == 206 => {
                let text = read(GetDlgItem(h, 205));
                let status = GetDlgItem(h, 207);
                match parse_keys(&text) {
                    Err(e) => set(status, &e),
                    Ok(keys) => {
                        let index = SESSIONS.with(|ss| {
                            let mut ss = ss.borrow_mut();
                            ss.get_mut(&(h as usize)).map(|s| {
                                s.release();
                                s.keys = keys;
                                s.app_index
                            })
                        });
                        if let Some(i) = index {
                            update(|v| {
                                if let Some(a) = v.apps.get_mut(i) {
                                    a.mapping = text;
                                }
                            });
                            save();
                            set(status, "Mapping saved.");
                        } else {
                            set(status, "Session unavailable.");
                        }
                    }
                }
                0
            }
            0x0002 => {
                SESSIONS.with(|ss| {
                    ss.borrow_mut().remove(&(h as usize));
                });
                0
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
    pub unsafe fn run() {
        load_prefs();
        let inst = GetModuleHandleW(null());
        for (name, p) in [
            (
                "WBSettings",
                settings_proc as unsafe extern "system" fn(H, u32, W, L) -> L,
            ),
            (
                "WBMain",
                proc as unsafe extern "system" fn(H, u32, W, L) -> L,
            ),
            (
                "WBGame",
                gameproc as unsafe extern "system" fn(H, u32, W, L) -> L,
            ),
        ] {
            let n = wide(name);
            let c = Wc {
                style: 0,
                proc: Some(p),
                extra: 0,
                wndextra: 0,
                instance: inst,
                icon: null_mut(),
                cursor: LoadCursorW(null_mut(), 32512usize as *const u16),
                bg: 6usize as H,
                menu: null(),
                name: n.as_ptr(),
            };
            RegisterClassW(&c);
        }
        let h = CreateWindowExW(
            0,
            wide("WBMain").as_ptr(),
            wide("WindowBridge — Android Manager").as_ptr(),
            0x00cf0000,
            100,
            80,
            740,
            620,
            null_mut(),
            null_mut(),
            inst,
            null_mut(),
        );
        ctl(h, "STATIC", "Apps", 0, 301, 20, 16, 250, 24);
        ctl(h, "BUTTON", "Settings", 0, 300, 570, 10, 130, 30);
        let list = ctl(
            h,
            "LISTBOX",
            "",
            0x00800000 | 0x0001 | 0x00020000,
            101,
            20,
            45,
            680,
            200,
        );
        let path = ctl(h, "EDIT", "", 0x00800000 | 0x0080, 0, 20, 255, 540, 26);
        ctl(h, "BUTTON", "Add APK", 0, 102, 570, 255, 130, 26);
        let game = ctl(h, "BUTTON", "Game Mode", 3, 103, 20, 295, 160, 26);
        ctl(
            h,
            "STATIC",
            "Key mapping: W=120,480;A=80,520",
            0,
            0,
            20,
            333,
            260,
            22,
        );
        let mapping = ctl(h, "EDIT", "", 0x00800000, 0, 20, 360, 540, 26);
        ctl(h, "BUTTON", "Save mapping", 0, 105, 570, 360, 130, 26);
        ctl(
            h,
            "STATIC",
            "Runtime executable path",
            0,
            302,
            20,
            402,
            300,
            22,
        );
        let runtime_edit = ctl(h, "EDIT", "", 0x00800000, 0, 20, 427, 540, 26);
        ctl(h, "BUTTON", "Save runtime", 0, 104, 570, 427, 130, 26);
        ctl(h, "BUTTON", "Open App", 0, 106, 20, 480, 160, 32);
        ctl(h, "BUTTON", "Open Full Emulator", 0, 107, 190, 480, 190, 32);
        ctl(h, "BUTTON", "Uninstall", 0, 108, 390, 480, 150, 32);
        let (mut runtime, apps) = load();
        if runtime.is_empty() {
            if let Ok(exe) = std::env::current_exe() {
                let r = exe.with_file_name("windowbridge-runtime.exe");
                if r.is_file() {
                    runtime = r.to_string_lossy().into_owned();
                }
            }
        }
        set(runtime_edit, &runtime);
        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                apps,
                runtime,
                list,
                path,
                runtime_edit,
                game,
                mapping,
                selected: None,
            })
        });
        MAIN.with(|v| *v.borrow_mut() = h);
        translate(h);
        DragAcceptFiles(h, 1);
        SetTimer(h, 1, 15000, null_mut());
        refresh();
        ShowWindow(h, 5);
        // Explorer can invoke the manager with an APK path from its context menu.
        if let Some(apk) = std::env::args()
            .skip(1)
            .find(|p| p.to_lowercase().ends_with(".apk") && std::path::Path::new(p).is_file())
        {
            set(path, &apk);
            if let Some(s) = state() {
                background(read(s.runtime_edit), Some(apk));
            }
        }
        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if !forward_key(&msg) {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
#[cfg(windows)]
fn main() {
    unsafe { app::run() }
}
