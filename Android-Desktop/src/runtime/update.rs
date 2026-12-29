// Releases live on GitHub: version.txt holds "<version>\n<sha256 of the installer>".
use std::{fs, process::Command};
const REPO: Option<&str> = option_env!("UPDATE_REPO");

pub fn newer(remote: &str, local: &str) -> bool {
    let parts = |v: &str| v.trim().split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u32>>();
    parts(remote) > parts(local)
}

fn run(program: &str, args: &[&str]) -> Option<String> {
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    let out = c.args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// True when a new installer was started and the caller should exit.
pub fn check(ask: &dyn Fn(&str) -> bool) -> bool {
    let Some(repo) = REPO.filter(|r| !r.is_empty()) else { return false };
    let base = format!("https://github.com/{repo}/releases/latest/download/");
    let Some(info) = run("curl.exe", &["-sfL", "--max-time", "5", &format!("{base}version.txt")]) else { return false };
    let mut lines = info.lines();
    let (Some(version), Some(hash)) = (lines.next(), lines.next()) else { return false };
    let hash = hash.trim().to_lowercase();
    if hash.len() != 64 || !newer(version, env!("CARGO_PKG_VERSION")) || !ask(version.trim()) {
        return false;
    }
    let file = std::env::temp_dir().join("Android-Desktop-Update.exe");
    let _ = fs::remove_file(&file);
    let Some(path) = file.to_str() else { return false };
    let ok = run("curl.exe", &["-sfL", "-o", path, &format!("{base}Android-Desktop-Setup.exe")]).is_some()
        && run("certutil.exe", &["-hashfile", path, "SHA256"]).is_some_and(|o| o.replace(' ', "").to_lowercase().contains(&hash));
    ok && Command::new(&file).spawn().is_ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn compares_versions() {
        assert!(super::newer("0.10.0", "0.9.1"));
        assert!(!super::newer("0.2.0", "0.2.0"));
    }
}
