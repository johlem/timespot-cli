"""Package a compiled TimeSpot executable and its attribution files."""
import argparse
import pathlib
import tarfile
import zipfile

p = argparse.ArgumentParser()
p.add_argument("--binary", required=True, type=pathlib.Path)
p.add_argument("--tag", required=True)
p.add_argument("--platform", required=True, choices=["linux-x86_64", "windows-x86_64", "macos-x86_64", "macos-aarch64"])
p.add_argument("--output", type=pathlib.Path, default=pathlib.Path("dist"))
args = p.parse_args()
root = pathlib.Path(__file__).resolve().parent.parent
args.output.mkdir(parents=True, exist_ok=True)
windows = args.platform.startswith("windows")
binary_name = "timespot.exe" if windows else "timespot"
base = f"timespot-{args.tag}-{args.platform}"
files = [(args.binary, binary_name), (root / "LICENSE", "LICENSE"), (root / "NOTICE", "NOTICE"), (root / "data/README.md", "DATA-ATTRIBUTION.md")]
if not all(path.is_file() for path, _ in files):
    raise SystemExit("Missing binary or attribution file")
if windows:
    output = args.output / f"{base}.zip"
    with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for path, name in files:
            archive.write(path, name)
else:
    output = args.output / f"{base}.tar.gz"
    with tarfile.open(output, "w:gz", compresslevel=9) as archive:
        for path, name in files:
            archive.add(path, arcname=name)
print(output)
