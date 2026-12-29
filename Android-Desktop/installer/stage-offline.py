"""Prepare local Android assets for the Windows offline installer."""
import argparse
import configparser
import pathlib
import re
import shutil


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", type=pathlib.Path, required=True)
    parser.add_argument("--scrcpy", type=pathlib.Path, required=True,
                        help="Directory containing Windows scrcpy.exe and its files")
    parser.add_argument("--destination", type=pathlib.Path, required=True,
                        help="New directory for the staged assets")
    parser.add_argument("--allow-aosp", action="store_true",
                        help="Allow an image without Google Play")
    parser.add_argument("--image-dir", type=pathlib.Path,
                        help="Complete x86_64 emulator image directory from a local build")
    args = parser.parse_args()
    sdk, scrcpy, destination = (p.resolve() for p in
                                (args.sdk, args.scrcpy, args.destination))
    if destination.exists():
        parser.error("Destination already exists. Choose a new directory.")
    custom = args.image_dir.resolve() if args.image_dir else None
    if destination.is_relative_to(sdk) or destination.is_relative_to(scrcpy) or (
            custom and destination.is_relative_to(custom)):
        parser.error("Destination must be outside the input directories.")
    for required in (sdk / "emulator/emulator.exe", sdk / "platform-tools/adb.exe",
                     scrcpy / "scrcpy.exe"):
        if not required.is_file():
            parser.error(f"Missing Windows component: {required}")
    images = []
    for variant in (["google_apis_playstore", "default"] if args.allow_aosp
                    else ["google_apis_playstore"]):
        for image in (sdk / "system-images").glob(f"android-*/{variant}/x86_64"):
            if (image / "system.img").is_file():
                try:
                    level = tuple(int(part) for part in
                                  image.parents[1].name.removeprefix("android-").split("."))
                except ValueError:
                    continue
                images.append((variant == "google_apis_playstore", level, image))
    if custom:
        for name in ("system.img", "vendor.img", "ramdisk.img", "kernel-ranchu",
                     "source.properties"):
            if not (custom / name).is_file():
                parser.error(f"Custom emulator image is missing {name}")
        props = dict(line.split("=", 1) for line in
                     (custom / "source.properties").read_text(encoding="utf-8").splitlines()
                     if "=" in line and not line.lstrip().startswith("#"))
        api = props.get("AndroidVersion.ApiLevel", "").strip()
        tag = props.get("SystemImage.TagId", "windowbridge").strip()
        if not api.isdigit() or not re.fullmatch(r"[A-Za-z0-9_]+", tag):
            parser.error("Invalid API level or image tag in source.properties.")
        if props.get("SystemImage.Abi", "").strip() != "x86_64":
            parser.error("Custom image must declare SystemImage.Abi=x86_64.")
        if tag != "google_apis_playstore" and not args.allow_aosp:
            parser.error("Use --allow-aosp for a custom image without Google Play.")
        image = custom
        image_relative = pathlib.Path("system-images") / f"android-{api}" / tag / "x86_64"
    else:
        if not images:
            parser.error("No suitable x86_64 image found in the local SDK.")
        image = max(images)[2]
        image_relative = image.relative_to(sdk)
    tools = [p for p in (sdk / "build-tools").glob("*") if (p / "aapt.exe").is_file()]
    if not tools:
        parser.error("Windows Android build-tools with aapt.exe are required.")
    def version(path):
        return tuple(int(x) if x.isdigit() else 0 for x in path.name.split("."))
    tools = max(tools, key=version)
    try:
        target = destination / "sdk"
        for source, relative in ((sdk / "emulator", "emulator"),
                                 (sdk / "platform-tools", "platform-tools"),
                                 (tools, f"build-tools/{tools.name}"),
                                 (image, image_relative)):
            shutil.copytree(source, target / relative)
        shutil.copytree(scrcpy, destination / "scrcpy")
        avd = destination / "avd/WindowBridge.avd"
        avd.mkdir(parents=True)
        image_path = image_relative.as_posix() + "/"
        major = int(image_relative.parents[1].name.removeprefix("android-").split(".")[0])
        ram = 4096 if major >= 37 else 2048
        (avd / "config.ini").write_text(
            "AvdId=WindowBridge\navd.ini.displayname=WindowBridge\n"
            "abi.type=x86_64\nhw.cpu.arch=x86_64\nhw.cpu.ncore=4\n"
            f"hw.ramSize={ram}\nhw.lcd.width=720\nhw.lcd.height=1280\n"
            "hw.lcd.density=320\nhw.keyboard=yes\nhw.gpu.enabled=yes\n"
            "hw.gpu.mode=auto\ndisk.dataPartition.size=2G\n"
            f"image.sysdir.1={image_path}\n"
            f"tag.id={image_relative.parent.name}\ntarget={image_relative.parents[1].name}\n",
            encoding="utf-8")
        (avd.parent / "WindowBridge.ini").write_text(
            f"avd.ini.encoding=UTF-8\npath={avd}\ntarget={image_relative.parents[1].name}\n",
            encoding="utf-8")
    except Exception:
        if destination.exists():
            shutil.rmtree(destination)
        raise
    print(f"Assets prepared in {destination}")
    print("Build with installer/build.ps1 -AssetDirectory pointing to that directory.")


if __name__ == "__main__":
    main()
