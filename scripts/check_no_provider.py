#!/usr/bin/env python3
"""AV-PLN-06: no API adapter and no provider login in the source or in a binary.

Usage: check_no_provider.py [BINARY...]
"""
from __future__ import annotations

from pathlib import Path
import re
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
FORBIDDEN = re.compile(
    r"api\.openai\.com|auth\.openai\.com|chatgpt\.com|api\.anthropic\.com|claude\.ai/|console\.anthropic|"
    r"generativelanguage\.googleapis|openrouter\.ai|api\.deepseek|api\.groq|"
    r"openai_api_key|anthropic_(?:api_key|auth_token|base_url)|gemini_api_key|claude_code_oauth|"
    r"x-api-key|authorization:\s*bearer|oauth2?/(?:authorize|token)|/v1/(?:messages|responses|chat/completions)|"
    r"\.credentials\.json|\.codex[\\/]auth",
    re.I,
)
NETWORK = re.compile(r"ws2_32|winhttp|wininet|dnsapi|webio", re.I)
CLIENTS = {"reqwest", "hyper", "ureq", "curl", "isahc", "surf", "tungstenite", "tokio-tungstenite", "rustls", "native-tls", "openssl", "async-openai"}


def problems(name: str, data: bytes, binary: bool) -> list[str]:
    # Windows keeps many strings in UTF-16.
    texts = [data.decode("latin-1")] + ([data.decode("utf-16-le", "ignore"), data[1:].decode("utf-16-le", "ignore")] if binary else [])
    patterns = [FORBIDDEN, NETWORK] if binary else [FORBIDDEN]
    return [f"{name}: {match.group(0)}" for text in texts for pattern in patterns for match in pattern.finditer(text)]


def main() -> None:
    # The check must be able to see what it looks for.
    assert problems("control", b"POST https://api.openai.com/v1/responses", False)
    assert problems("control", "WINHTTP.dll".encode("utf-16-le"), True)

    found: list[str] = []
    sources = [path for folder in ("crates", "schemas") for path in sorted((ROOT / folder).rglob("*")) if path.is_file() and "target" not in path.parts]
    assert len(sources) > 20, "the source was not found"
    for path in sources:
        found += problems(str(path.relative_to(ROOT)), path.read_bytes(), False)
    packages = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))["package"]
    found += [f"Cargo.lock: {p['name']}" for p in packages if p["name"] in CLIENTS]
    for name in sys.argv[1:]:
        found += problems(name, Path(name).read_bytes(), True)
    if found:
        raise SystemExit("provider, login or network found:\n" + "\n".join(sorted(set(found))))
    print(f"AV-PLN-06: 0 occurrences in {len(sources)} source files, {len(packages)} packages and {len(sys.argv) - 1} binaries")


if __name__ == "__main__":
    main()
