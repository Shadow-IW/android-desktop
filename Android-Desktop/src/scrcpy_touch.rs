//! Optional game touch transport for matching scrcpy 4.0 and 5.2 servers.
//! The scrcpy wire protocol is version-specific.
use std::{
    io::{Read, Write},
    net::{Shutdown, TcpStream},
    path::Path,
    process::{Child, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub fn packet(action: u8, pointer: u64, x: u16, y: u16, width: u16, height: u16) -> [u8; 32] {
    let mut out = [0; 32];
    out[0] = 2;
    out[1] = action;
    out[2..10].copy_from_slice(&pointer.to_be_bytes());
    out[10..14].copy_from_slice(&(x as u32).to_be_bytes());
    out[14..18].copy_from_slice(&(y as u32).to_be_bytes());
    out[18..20].copy_from_slice(&width.to_be_bytes());
    out[20..22].copy_from_slice(&height.to_be_bytes());
    if action != 1 {
        out[22..24].copy_from_slice(&u16::MAX.to_be_bytes());
    }
    out
}

pub struct TouchConnection {
    socket: TcpStream,
    child: Child,
    adb: std::path::PathBuf,
    serial: String,
    port: String,
    remote: String,
    pub width: u16,
    pub height: u16,
}

impl TouchConnection {
    pub fn connect(adb: &Path, serial: &str, scrcpy: &Path) -> Result<Self, String> {
        use super::command;
        let jar = scrcpy
            .parent()
            .ok_or("Invalid scrcpy path")?
            .join("scrcpy-server");
        if !jar.is_file() {
            return Err("scrcpy-server not found".into());
        }
        let version = command(scrcpy)
            .arg("--version")
            .output()
            .map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&version.stdout);
        let version = text
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .filter(|v| matches!(*v, "4.0" | "5.2"))
            .ok_or("Unsupported scrcpy version")?;
        let size = command(adb)
            .args(["-s", serial, "shell", "wm", "size"])
            .output()
            .map_err(|e| e.to_string())?;
        let size = String::from_utf8_lossy(&size.stdout)
            .lines()
            .rev()
            .find_map(|l| {
                let (w, h) = l.split_once(':')?.1.trim().split_once('x')?;
                Some((w.parse::<u16>().ok()?, h.parse::<u16>().ok()?))
            })
            .filter(|(w, h)| *w > 0 && *h > 0)
            .ok_or("Cannot read Android display size")?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?;
        let scid = ((stamp.subsec_nanos() ^ std::process::id()) & 0x7fff_ffff).max(1);
        let remote = format!("/data/local/tmp/windowbridge-{scid:08x}.jar");
        let push = command(adb)
            .args(["-s", serial, "push"])
            .arg(&jar)
            .arg(&remote)
            .output()
            .map_err(|e| e.to_string())?;
        if !push.status.success() {
            return Err("Could not copy scrcpy server".into());
        }
        let forward = command(adb)
            .args([
                "-s",
                serial,
                "forward",
                "tcp:0",
                &format!("localabstract:scrcpy_{scid:08x}"),
            ])
            .output()
            .map_err(|e| e.to_string())?;
        let port = String::from_utf8_lossy(&forward.stdout).trim().to_string();
        if !forward.status.success() || port.parse::<u16>().is_err() {
            let _ = command(adb)
                .args(["-s", serial, "shell", "rm", "-f", &remote])
                .status();
            return Err("Could not open scrcpy control connection".into());
        }
        let mut server = command(adb);
        if let Some(path) = std::env::var_os("WINDOWBRIDGE_TOUCH_LOG") {
            if let Ok(log) = std::fs::File::options()
                .create(true)
                .append(true)
                .open(path)
            {
                if let Ok(errors) = log.try_clone() {
                    server.stdout(Stdio::from(log)).stderr(Stdio::from(errors));
                }
            }
        } else {
            server.stdout(Stdio::null()).stderr(Stdio::null());
        }
        let child = server
            .args([
                "-s",
                serial,
                "shell",
                &format!("CLASSPATH={remote}"),
                "app_process",
                "/",
                "com.genymobile.scrcpy.Server",
                version,
                &format!("scid={scid:08x}"),
                "tunnel_forward=true",
                "video=false",
                "audio=false",
                "control=true",
                "send_device_meta=false",
                "send_dummy_byte=true",
                "clipboard_autosync=false",
                "cleanup=false",
            ])
            .stdin(Stdio::null())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                let _ = command(adb)
                    .args(["-s", serial, "forward", "--remove", &format!("tcp:{port}")])
                    .status();
                let _ = command(adb)
                    .args(["-s", serial, "shell", "rm", "-f", &remote])
                    .status();
                return Err(e.to_string());
            }
        };
        let deadline = Instant::now() + Duration::from_secs(8);
        let socket = loop {
            if Instant::now() >= deadline || child.try_wait().ok().flatten().is_some() {
                break None;
            }
            if let Ok(mut socket) = TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap()))
            {
                let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
                let mut dummy = [0];
                if socket.read_exact(&mut dummy).is_ok() {
                    let _ = socket.set_read_timeout(None);
                    break Some(socket);
                }
            }
            thread::sleep(Duration::from_millis(100));
        };
        let Some(socket) = socket else {
            let _ = child.kill();
            let _ = child.wait();
            let _ = command(adb)
                .args(["-s", serial, "forward", "--remove", &format!("tcp:{port}")])
                .status();
            let _ = command(adb)
                .args(["-s", serial, "shell", "rm", "-f", &remote])
                .status();
            return Err("scrcpy control server did not start".into());
        };
        let _ = socket.set_nodelay(true);
        Ok(Self {
            socket,
            child,
            adb: adb.into(),
            serial: serial.into(),
            port,
            remote,
            width: size.0,
            height: size.1,
        })
    }
    pub fn send(&mut self, action: u8, pointer: u64, x: u16, y: u16) -> std::io::Result<()> {
        self.socket
            .write_all(&packet(action, pointer, x, y, self.width, self.height))
    }
}
impl Drop for TouchConnection {
    fn drop(&mut self) {
        use super::command;
        let _ = self.socket.shutdown(Shutdown::Both);
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = command(&self.adb)
            .args([
                "-s",
                &self.serial,
                "forward",
                "--remove",
                &format!("tcp:{}", self.port),
            ])
            .status();
        let _ = command(&self.adb)
            .args(["-s", &self.serial, "shell", "rm", "-f", &self.remote])
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn touch_packet_layout() {
        let p = packet(0, 0x102030405060708, 120, 480, 720, 1280);
        assert_eq!(&p[..10], &[2, 0, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(
            &p[10..24],
            &[0, 0, 0, 120, 0, 0, 1, 224, 2, 208, 5, 0, 255, 255]
        );
        assert_eq!(&packet(1, 1, 0, 0, 1, 1)[22..24], &[0, 0]);
    }
    #[cfg(unix)]
    #[test]
    fn local_transport_round_trip() {
        use std::{fs, net::TcpListener, os::unix::fs::PermissionsExt};
        let dir = std::env::temp_dir().join(format!("wb-touch-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let adb = dir.join("adb");
        let scrcpy = dir.join("scrcpy");
        fs::write(dir.join("scrcpy-server"), b"fixture").unwrap();
        fs::write(&scrcpy, "#!/bin/sh\necho 'scrcpy 4.0'\n").unwrap();
        fs::write(&adb, format!("#!/bin/sh\ncase \"$*\" in\n*'wm size'*) echo 'Physical size: 720x1280';;\n*'forward tcp:0'*) echo {port};;\n*'app_process'*) exec sleep 30;;\nesac\n")).unwrap();
        for path in [&adb, &scrcpy] {
            fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket.write_all(&[0]).unwrap();
            let mut bytes = [0; 64];
            socket.read_exact(&mut bytes).unwrap();
            bytes
        });
        let mut connection = TouchConnection::connect(&adb, "test", &scrcpy).unwrap();
        connection.send(0, 1, 120, 480).unwrap();
        connection.send(0, 2, 200, 400).unwrap();
        let bytes = server.join().unwrap();
        assert_eq!(&bytes[..32], &packet(0, 1, 120, 480, 720, 1280));
        assert_eq!(&bytes[32..], &packet(0, 2, 200, 400, 720, 1280));
        drop(connection);
        fs::remove_dir_all(dir).unwrap();
    }
}
