#[path = "../src/scrcpy_touch.rs"]
mod scrcpy_touch;
use std::{path::Path, process::Command, thread, time::Duration};
fn command<P: AsRef<std::ffi::OsStr>>(p: P) -> Command {
    Command::new(p)
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let mut touch =
        scrcpy_touch::TouchConnection::connect(Path::new(&a[1]), &a[2], Path::new(&a[3])).unwrap();
    println!("Connected {}x{}", touch.width, touch.height);
    touch.send(0, 1, 350, 900).unwrap();
    for i in 1..=15 {
        thread::sleep(Duration::from_millis(30));
        touch.send(2, 1, 350, 900 - i * 35).unwrap();
    }
    touch.send(1, 1, 350, 375).unwrap();
    thread::sleep(Duration::from_millis(400));
    touch.send(0, 1, 120, 480).unwrap();
    touch.send(0, 2, 240, 480).unwrap();
    touch.send(2, 1, 140, 460).unwrap();
    thread::sleep(Duration::from_millis(200));
    touch.send(1, 2, 240, 480).unwrap();
    touch.send(1, 1, 140, 460).unwrap();
    thread::sleep(Duration::from_millis(300));
}
