#!/usr/bin/env python3
"""Fail closed when a third-party Rust dependency appears without a review.

Reviewed packages are pinned by name, version and checksum. A new package, a new
version or a git source fails until docs/DEPENDENCY-AND-LICENSE-INVENTORY.md is updated.
"""
from __future__ import annotations

from pathlib import Path
import tomllib

CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
REVIEWED = {
    ("windows", "0.101.0", "fa86febe1d5f623619e56067e9c6f84c368cf94f9f36df738875a0dc5affd752"),
    ("windows-collections", "0.101.0", "c988c3f56b2a0cf740d2837950f25c43539ea6c004a5244085ce6749e1c61f29"),
    ("windows-core", "0.101.0", "27abecb0bac0f1602c4e0d0c885aca58e9a2a25d852135b96e4d0f9daf989aac"),
    ("windows-future", "0.101.0", "6c1de418ec955682054a08c9a2925719c76af9408397fd89fc7c2418bd3b2551"),
    ("windows-link", "0.101.0", "f4e57b2aae53a240c62b65069a63eaf8d5fa747f5d0d8e670c5210a98847bce4"),
    ("windows-numerics", "0.101.0", "5d54e417b9761be91da0ab663a5e393e9e54820e55fa9a1d902b978bda3a71ba"),
    ("windows-reference", "0.101.0", "f0a017bb8eab108f37103deaa4eaad24ce324c30c6f72628a59250be24c87466"),
    ("windows-result", "0.101.0", "a02baed928b12dbc90e3a37d1504af179d275e13427510f6bcded0607c9251a7"),
    ("windows-strings", "0.101.0", "3301e29c2a308301e0e84fe4242684b1310864f3e15aba65b4ae41f1a44f7f95"),
    ("windows-threading", "0.101.0", "4e1e41d72a0564ebe2cbb9487ed918acfc71d541683b84816a424dc3c7939592"),
    ("windows-time", "0.101.0", "186ef23b1710095987bf5281bd19e3669934d4353946f24cbdcfd0ed4f2deff6"),
}

lock = Path(__file__).resolve().parents[1] / "Cargo.lock"
packages = tomllib.loads(lock.read_text(encoding="utf-8"))["package"]
external = [p for p in packages if "source" in p]
unreviewed = [
    f"{p['name']} {p['version']} ({p['source']})"
    for p in external
    if p["source"] != CRATES_IO or (p["name"], p["version"], p.get("checksum")) not in REVIEWED
]
if unreviewed:
    raise SystemExit(
        "dependency without review: " + ", ".join(unreviewed) + ". Update "
        "docs/DEPENDENCY-AND-LICENSE-INVENTORY.md and this list before merging"
    )
print(f"dependency audit: {len(external)} reviewed third-party packages, the rest is local")
