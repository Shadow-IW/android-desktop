"""Extract the official Android 36 x86_64 AOSP image into an SDK directory."""
import hashlib
import pathlib
import sys
import zipfile

archive = pathlib.Path(sys.argv[1])
sdk = pathlib.Path(sys.argv[2])
digest = hashlib.sha1()
with archive.open("rb") as source:
    for block in iter(lambda: source.read(1024 * 1024), b""):
        digest.update(block)
if digest.hexdigest() != "829c076e8ff448a336097ae25a355b495ba36e2c":
    raise SystemExit("Image checksum does not match the Android SDK repository")
destination = sdk / "system-images" / "android-36" / "default"
destination.mkdir(parents=True, exist_ok=True)
with zipfile.ZipFile(archive) as image:
    for item in image.infolist():
        path = pathlib.PurePosixPath(item.filename)
        if path.is_absolute() or ".." in path.parts or not path.parts or path.parts[0] != "x86_64":
            raise SystemExit("Unexpected image path")
    image.extractall(destination)
print(destination / "x86_64")
