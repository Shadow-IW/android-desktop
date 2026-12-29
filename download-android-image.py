"""Download the official Android 16 x86_64 SDK image after license review."""
import argparse, hashlib, pathlib, urllib.request

URL = "https://dl.google.com/android/repository/sys-img/android/x86_64-36_r02.zip"
SHA1 = "829c076e8ff448a336097ae25a355b495ba36e2c"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--accept-license", action="store_true",
                    help="Confirm you reviewed https://developer.android.com/studio/terms")
args = parser.parse_args()
if not args.accept_license:
    parser.error("Review https://developer.android.com/studio/terms, then pass --accept-license if you agree.")
target = pathlib.Path(__file__).resolve().parent / "android-36-x86_64.zip"
if target.exists():
    parser.error(f"{target} already exists. Move or rename it before downloading.")
temp = target.with_suffix(".zip.part")
digest = hashlib.sha1()
try:
    with urllib.request.urlopen(URL, timeout=180) as response, temp.open("xb") as output:
        while block := response.read(1024 * 1024):
            output.write(block)
            digest.update(block)
    if digest.hexdigest() != SHA1:
        raise RuntimeError("Image checksum mismatch")
    temp.rename(target)
    print(f"Downloaded and verified {target}")
except Exception:
    if temp.exists(): temp.unlink()
    raise
