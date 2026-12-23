"""Licenses of everything inside the installer."""
import json
import subprocess
import sys
from pathlib import Path


def section(title, text):
    print("=" * 78, title, "=" * 78, text.strip(), "", sep="\n")


engine = Path(sys.argv[1])
command = ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-gnu"]
for package in sorted(json.loads(subprocess.check_output(command))["packages"], key=lambda p: p["name"]):
    if package["source"] is None:
        continue
    folder = Path(package["manifest_path"]).parent
    texts = sorted(path for path in folder.iterdir() if path.name.upper().startswith(("LICENSE", "COPYING", "UNLICENSE")))
    if not texts:
        sys.exit(f"no license text: {package['name']}")
    section(f"{package['name']} {package['version']} ({package['license']})", "\n\n".join(path.read_text(encoding="utf-8") for path in texts))
section("whisper.cpp v1.9.2, com ggml (MIT)", (engine / "LICENSE").read_text(encoding="utf-8"))
gcc = Path("/usr/share/doc/gcc-mingw-w64-x86-64-posix-runtime/copyright")
section("libstdc++ e libgcc (GPL-3 com a GCC Runtime Library Exception)", gcc.read_text(encoding="utf-8"))
section("GPL-3", Path("/usr/share/common-licenses/GPL-3").read_text(encoding="utf-8"))
section("winpthreads (mingw-w64)", Path("/usr/share/doc/mingw-w64-x86-64-dev/copyright").read_text(encoding="utf-8"))
