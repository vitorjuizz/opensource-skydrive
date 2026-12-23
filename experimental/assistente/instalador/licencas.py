"""Licenses of everything inside the installer."""
import json
import subprocess
import sys
from pathlib import Path


def section(title, text):
    print("=" * 78, title, "=" * 78, text.strip(), "", sep="\n")


engine = Path(sys.argv[1])
command = ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-gnu"]
packages = json.loads(subprocess.check_output(command))["packages"]
# Published without the text of the same project.
same = {"is": "str0m", "str0m-proto": "str0m", "str0m-rust-crypto": "str0m", "asn1-rs-impl": "asn1-rs"}
places = {package["name"]: Path(package["manifest_path"]).parent for package in packages}
for package in sorted(packages, key=lambda p: p["name"]):
    if package["source"] is None:
        continue
    folder = places[same.get(package["name"], package["name"])]
    texts = sorted(path for path in [*folder.iterdir(), *folder.glob("LICENSES/*")] if path.is_file() and (path.parent.name == "LICENSES" or path.name.upper().startswith(("LICENSE", "COPYING", "UNLICENSE"))))
    if not texts:
        sys.exit(f"no license text: {package['name']}")
    section(f"{package['name']} {package['version']} ({package['license']})", "\n\n".join(path.read_text(encoding="utf-8") for path in texts))
section("libopus (BSD-3-Clause)", (places["opusic-sys"] / "opus" / "COPYING").read_text(encoding="utf-8"))
section("whisper.cpp v1.9.2, com ggml (MIT)", (engine / "LICENSE").read_text(encoding="utf-8"))
gcc = Path("/usr/share/doc/gcc-mingw-w64-x86-64-posix-runtime/copyright")
section("libstdc++ e libgcc (GPL-3 com a GCC Runtime Library Exception)", gcc.read_text(encoding="utf-8"))
section("GPL-3", Path("/usr/share/common-licenses/GPL-3").read_text(encoding="utf-8"))
section("winpthreads (mingw-w64)", Path("/usr/share/doc/mingw-w64-x86-64-dev/copyright").read_text(encoding="utf-8"))
