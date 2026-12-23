#!/usr/bin/env python3
"""Offline structural checks for the versioned JSON contracts."""
from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCHEMAS = ROOT / "schemas" / "v1"
CORRELATION = {"session_id", "action_id", "correlation_id"}


def load(name: str) -> dict:
    with (SCHEMAS / name).open(encoding="utf-8") as handle:
        value = json.load(handle)
    if not isinstance(value, dict):
        raise AssertionError(f"{name}: root must be an object")
    if value.get("$schema") != "https://json-schema.org/draft/2020-12/schema":
        raise AssertionError(f"{name}: unsupported or missing JSON Schema draft")
    if not str(value.get("$id", "")).startswith("https://opensource-skydrive.local/schemas/v1/"):
        raise AssertionError(f"{name}: missing stable local schema id")
    return value


def required_properties(schema: dict, name: str) -> set[str]:
    properties = schema.get("properties")
    required = set(schema.get("required", []))
    if not isinstance(properties, dict) or not required <= set(properties):
        raise AssertionError(f"{name}: required properties must be declared")
    return required


def main() -> None:
    event = load("event.schema.json")
    action = load("action-proposal.schema.json")
    error = load("error.schema.json")

    for name, schema in [
        ("event.schema.json", event),
        ("action-proposal.schema.json", action),
        ("error.schema.json", error),
    ]:
        required_properties(schema, name)
        if schema.get("additionalProperties") is not False:
            raise AssertionError(f"{name}: must reject unversioned extra data")

    for name, schema in [("event.schema.json", event), ("action-proposal.schema.json", action)]:
        if not CORRELATION <= set(schema["required"]):
            raise AssertionError(f"{name}: correlation fields must be required")
    if "correlation_id" not in set(error["required"]):
        raise AssertionError("error.schema.json: correlation_id must be required")

    kinds = set(action["properties"]["kind"]["enum"])
    for required_kind in {"observe", "guide", "click", "type_text", "key_combo", "delete", "send", "purchase", "install"}:
        if required_kind not in kinds:
            raise AssertionError(f"action-proposal.schema.json: missing action kind {required_kind}")

    target = action["properties"].get("target_id")
    if not isinstance(target, dict) or target.get("type") != "string":
        raise AssertionError("action-proposal.schema.json: target_id must be an optional string")

    errors = set(error["properties"]["code"]["enum"])
    for code in {"payment_forbidden", "high_risk_requires_local_approval", "input_injection_not_enabled", "capability_unavailable"}:
        if code not in errors:
            raise AssertionError(f"error.schema.json: missing stable code {code}")

    print("schemas: valid JSON and v1 safety contract checks passed")


if __name__ == "__main__":
    main()
