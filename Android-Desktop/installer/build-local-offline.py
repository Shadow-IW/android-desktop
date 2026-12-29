"""Assemble an offline installer from locally supplied Windows components."""
import argparse
import pathlib
import re
import shutil
import struct
import zipfile


class ArchiveView:
    """Expose the appended part of a file as a standalone ZIP stream."""

    def __init__(self, file):
        self.file = file
        self.start = file.tell()

    def tell(self):
        return self.file.tell() - self.start

    def seek(self, offset, whence=0):
        if whence == 0:
            self.file.seek(self.start + offset)
        else:
            self.file.seek(offset, whence)
        return self.tell()

    def write(self, data):
        return self.file.write(data)

    def flush(self):
        self.file.flush()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("base", "sdk", "scrcpy", "image", "output"):
        parser.add_argument("--" + name, required=True, type=pathlib.Path)
    args = parser.parse_args()
    base, sdk, scrcpy, image, output = (
        getattr(args, name).resolve() for name in ("base", "sdk", "scrcpy", "image", "output")
    )
    for path in (base, sdk / "emulator/emulator.exe", sdk / "platform-tools/adb.exe",
                 scrcpy / "scrcpy.exe", scrcpy / "scrcpy-server"):
        if not path.is_file():
            parser.error(f"Missing file: {path}")
    for name in ("system.img", "vendor.img", "ramdisk.img", "kernel-ranchu",
                 "source.properties"):
        if not (image / name).is_file():
            parser.error(f"Missing image file: {name}")
    props = dict(line.split("=", 1) for line in
                 (image / "source.properties").read_text(encoding="utf-8").splitlines()
                 if "=" in line and not line.lstrip().startswith("#"))
    api = props.get("AndroidVersion.ApiLevel", "").strip()
    tag = props.get("SystemImage.TagId", "windowbridge").strip()
    if not api.isdigit() or not re.fullmatch(r"[A-Za-z0-9_]+", tag):
        parser.error("Invalid image API or tag.")
    if props.get("SystemImage.Abi", "").strip() != "x86_64":
        parser.error("An x86_64 image is required.")
    ram = 4096 if int(api) >= 37 else 2048
    tools = [p for p in (sdk / "build-tools").glob("*") if (p / "aapt.exe").is_file()]
    if not tools:
        parser.error("Windows build-tools with aapt.exe are required.")
    tools = max(tools, key=lambda p: tuple(int(n) for n in re.findall(r"\d+", p.name)))
    roots = [(sdk / "emulator", "sdk/emulator"),
             (sdk / "platform-tools", "sdk/platform-tools"),
             (tools, "sdk/build-tools/" + tools.name),
             (scrcpy, "scrcpy"),
             (image, f"sdk/system-images/android-{api}/{tag}/x86_64")]
    if any(output.is_relative_to(root) for root, _ in roots):
        parser.error("Output must be outside the input directories.")
    created = False
    try:
        with output.open("xb") as dst:
            created = True
            with base.open("rb") as src:
                shutil.copyfileobj(src, dst, 1024 * 1024)
            start = dst.tell()
            with zipfile.ZipFile(ArchiveView(dst), "w", zipfile.ZIP_DEFLATED,
                                 compresslevel=6, allowZip64=True) as archive:
                for root, prefix in roots:
                    for path in root.rglob("*"):
                        if path.is_file() and not path.is_symlink():
                            archive.write(path, prefix + "/" + path.relative_to(root).as_posix())
                image_path = f"system-images/android-{api}/{tag}/x86_64/"
                archive.writestr("avd/WindowBridge.avd/config.ini",
                    "AvdId=WindowBridge\navd.ini.displayname=WindowBridge\n"
                    "abi.type=x86_64\nhw.cpu.arch=x86_64\nhw.cpu.ncore=4\n"
                    f"hw.ramSize={ram}\nhw.lcd.width=720\nhw.lcd.height=1280\n"
                    "hw.lcd.density=320\nhw.keyboard=yes\nhw.gpu.enabled=yes\n"
                    "hw.gpu.mode=auto\ndisk.dataPartition.size=2G\n"
                    f"image.sysdir.1={image_path}\ntag.id={tag}\ntarget=android-{api}\n")
                archive.writestr("avd/WindowBridge.ini",
                    f"avd.ini.encoding=UTF-8\npath=WindowBridge.avd\ntarget=android-{api}\n")
            size = dst.tell() - start
            dst.write(struct.pack("<Q", size) + b"WBDATA01")
    except Exception:
        if created:
            output.unlink(missing_ok=True)
        raise
    print(f"Created {output}")


if __name__ == "__main__":
    main()
