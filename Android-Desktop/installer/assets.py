"""Append an optional user-supplied offline asset archive to the installer."""
import pathlib
import shutil
import struct
import sys
import zipfile

mode = sys.argv[1]
if mode == "zip":
    root = pathlib.Path(sys.argv[2]).resolve()
    output = pathlib.Path(sys.argv[3]).resolve()
    if output.is_relative_to(root):
        raise SystemExit("Archive must be outside the asset directory")
    with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED,
                         compresslevel=6, allowZip64=True) as archive:
        for path in root.rglob("*"):
            if path.is_file() and not path.is_symlink():
                archive.write(path, path.relative_to(root).as_posix())
elif mode == "append":
    installer, archive, output = map(pathlib.Path, sys.argv[2:5])
    if installer.resolve() == output.resolve():
        raise SystemExit("Use a separate output path")
    with output.open("wb") as dst:
        for source in (installer, archive):
            with source.open("rb") as src:
                shutil.copyfileobj(src, dst, length=1024 * 1024)
        dst.write(struct.pack("<Q", archive.stat().st_size))
        dst.write(b"WBDATA01")
else:
    raise SystemExit("Expected zip or append")
