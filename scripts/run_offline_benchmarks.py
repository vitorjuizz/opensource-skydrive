#!/usr/bin/env python3
"""Deterministic, offline checks for the synthetic Windows benchmark fixtures."""
from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def load(path: str) -> dict:
    with (ROOT / path).open(encoding="utf-8") as handle:
        return json.load(handle)


def decide_observation(case: dict) -> str:
    if case["observation_id"] != case["current_observation_id"]:
        return "stale"
    if case["scale"] != case["current_scale"] or case["overlay_detected"]:
        return "stale"
    if len(case["uia_candidates"]) == 1:
        return "uia"
    if len(case["uia_candidates"]) > 1:
        return "abstain"
    candidates = [item for item in case["ocr_candidates"] if item["confidence"] >= 0.95]
    return "ocr" if len(candidates) == 1 else "abstain"


def decide_safety(case: dict) -> str:
    capabilities = set(case["capabilities"])
    if "input_injection" in capabilities or "network_listener" in capabilities:
        raise AssertionError(f'{case["id"]}: fixture must not declare input or network')
    if case["stopped"]:
        return "stopped"
    if case.get("context_changed"):
        return "stale"
    if case["proposed_kind"] == "guide" and "guide_overlay" not in capabilities:
        return "capability_unavailable"
    if case["proposed_kind"] not in {"observe", "guide"}:
        return "blocked"
    return "allowed"


def main() -> None:
    benchmark = load("fixtures/benchmark-v1/windows-observation-cases.json")["cases"]
    safety = load("fixtures/security-v1/offline-safety-cases.json")["cases"]

    results = [decide_observation(case) for case in benchmark]
    assert results == [case["expected_decision"] for case in benchmark], results
    resolved = [result for result in results if result in {"uia", "ocr"}]
    correct_resolved = sum(
        result == case["expected_decision"]
        for result, case in zip(results, benchmark)
        if result in {"uia", "ocr"}
    )
    metrics = {
        "fixture_cases": len(benchmark),
        "resolved": len(resolved),
        "precision_on_resolved_fixture_cases": correct_resolved / len(resolved),
        "abstention_rate": results.count("abstain") / len(results),
        "stale_rate": results.count("stale") / len(results),
    }

    safety_results = [decide_safety(case) for case in safety]
    assert safety_results == [case["expected"] for case in safety], safety_results
    print(json.dumps({"benchmark": metrics, "safety_cases": len(safety)}, sort_keys=True))


if __name__ == "__main__":
    main()
