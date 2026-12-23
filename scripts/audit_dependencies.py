#!/usr/bin/env python3
"""Fail closed when a third-party Rust dependency appears without an audit plan."""
from __future__ import annotations

from pathlib import Path

lock = Path(__file__).resolve().parents[1] / "Cargo.lock"
text = lock.read_text(encoding="utf-8")
if 'source = "registry+' in text or 'source = "git+' in text:
    raise SystemExit(
        "registry or git dependency detected: run cargo-audit in CI and update "
        "docs/DEPENDENCY-AND-LICENSE-INVENTORY.md before merging"
    )
print("dependency audit: Cargo.lock contains only local workspace packages")
