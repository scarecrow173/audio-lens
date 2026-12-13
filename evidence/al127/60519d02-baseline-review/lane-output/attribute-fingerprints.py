import importlib.util
import json
import re
import sys
from pathlib import Path

spec = importlib.util.spec_from_file_location(
    "verify_fingerprint_attribution",
    Path(__file__).with_name("verify-fingerprint-attribution.py"),
)
verify_fingerprint_attribution = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verify_fingerprint_attribution)
fingerprint_job = verify_fingerprint_attribution.fingerprint_job

NEW_REV = "60519d022002566c737d53eb7994baef61b3cd4f"
OLD_REV = "36867defc8db395768ddf397bfe746466dcb8542"
ID1 = "IN-0000000000000000000001"
ID2 = "IN-0000000000000000000002"
ADDED_FINITE_RECORDS = {
    "input.valid_sample_count",
    "input.nonfinite_missing_fraction",
    "level.finite_sample_peak",
    "level.finite_dc_offset",
    "level.finite_rms_dbfs",
}
DROP = object()


def transform_policy_drift(node):
    if isinstance(node, dict):
        if node.get("feature_id") in ADDED_FINITE_RECORDS:
            return DROP
        out = {}
        for key, child in node.items():
            transformed = transform_policy_drift(child)
            if transformed is not DROP:
                out[key] = transformed
        return out
    if isinstance(node, list):
        out = []
        for child in node:
            if child == "ruviform-audio-core":
                continue
            transformed = transform_policy_drift(child)
            if transformed is not DROP:
                out.append(transformed)
        return out
    return node


def fingerprint_with_policy_transform(job_dir, original_job, fixture, scratch_root, rev_rewrite):
    parse_original = verify_fingerprint_attribution.json_loads_distinguishing_floats

    def parse_transformed(text):
        return transform_policy_drift(parse_original(text))

    verify_fingerprint_attribution.json_loads_distinguishing_floats = parse_transformed
    try:
        return fingerprint_job(job_dir, original_job, fixture, scratch_root, rev_rewrite)
    finally:
        verify_fingerprint_attribution.json_loads_distinguishing_floats = parse_original


def diffs(a, b):
    return sorted(k for k in set(a) | set(b) if a.get(k) != b.get(k))


def rev_paths(snapshot_job, canonical_rel):
    raw_rel = canonical_rel.replace("IN-#1", ID1).replace("IN-#2", ID2)
    path = snapshot_job / raw_rel
    if not path.exists():
        return ["<missing in snapshot>"]
    value = json.loads(path.read_text(encoding="utf-8"))
    paths = []

    def walk(node, json_path):
        if node == NEW_REV:
            paths.append(json_path)
        elif isinstance(node, dict):
            for key, child in node.items():
                walk(child, f"{json_path}.{key}" if json_path else key)
        elif isinstance(node, list):
            for index, child in enumerate(node):
                walk(child, f"{json_path}[{index}]")

    walk(value, "")
    return sorted(set(re.sub(r"\[\d+\]", "[*]", p) for p in paths))


def windows_join(*parts):
    return "\\".join(str(p).strip("\\/") for p in parts)


def main(argv):
    if len(argv) != 5:
        print(
            "usage: attribute-fingerprints.py <snapshot-root> <scratch-root> <pinned-json> <candidate-json>",
            file=sys.stderr,
        )
        return 2
    snapshot_root = Path(argv[1])
    scratch_root = argv[2]
    pinned = json.loads(Path(argv[3]).read_text(encoding="utf-8"))
    candidate = json.loads(Path(argv[4]).read_text(encoding="utf-8"))
    cell_by_container = {"wav": "pipeline/e2e", "avi": "pipeline/avi", "mp4": "pipeline/mp4"}
    grouped = {cell: [] for cell in cell_by_container.values()}

    for job_dir in sorted(p for p in snapshot_root.iterdir() if p.name.startswith("JOB-")):
        metadata = job_dir / "inputs" / ID1 / "metadata.json"
        if not metadata.exists():
            continue
        try:
            container = json.loads(metadata.read_text(encoding="utf-8"))["container"]
        except (json.JSONDecodeError, KeyError):
            continue
        cell = cell_by_container.get(container)
        if cell:
            grouped[cell].append((job_dir, container))

    result = {"cells": {}, "new_rev": NEW_REV, "old_rev": OLD_REV}
    for cell, jobs in grouped.items():
        candidate_fp = candidate["cells"][cell]["fingerprint"]
        pinned_fp = pinned["cells"][cell]["fingerprint"]
        observations = []
        selected = None
        selected_actual = None
        for job_dir, container in jobs:
            original_job = windows_join(scratch_root, "jobs", job_dir.name)
            fixture = windows_join(scratch_root, f"inputs-{container}")
            actual, _ = fingerprint_job(job_dir, original_job, fixture, scratch_root)
            actual_diffs = diffs(actual, candidate_fp)
            observation = {
                "job": job_dir.name,
                "job_dir": job_dir,
                "container": container,
                "original_job": original_job,
                "fixture": fixture,
                "actual_diff_count": len(actual_diffs),
                "actual_file_count": len(actual),
            }
            observations.append(observation)
            if len(actual_diffs) == 0 and len(actual) == len(candidate_fp):
                selected = observation
                selected_actual = actual
                break
            if selected is None or (
                -observation["actual_diff_count"],
                observation["actual_file_count"],
                observation["job"],
            ) > (
                -selected["actual_diff_count"],
                selected["actual_file_count"],
                selected["job"],
            ):
                selected = observation
                selected_actual = actual
        if not observations:
            result["cells"][cell] = {"error": "no captured job"}
            continue
        rewritten, _ = fingerprint_job(
            selected["job_dir"],
            selected["original_job"],
            selected["fixture"],
            scratch_root,
            (NEW_REV, OLD_REV),
        )
        policy_rewritten, _ = fingerprint_with_policy_transform(
            selected["job_dir"],
            selected["original_job"],
            selected["fixture"],
            scratch_root,
            (NEW_REV, OLD_REV),
        )
        differing_files = diffs(pinned_fp, candidate_fp)
        result["cells"][cell] = {
            "job": selected["job"],
            "container": selected["container"],
            "snapshot_jobs": len(jobs),
            "fingerprinted_jobs": len(observations),
            "captured_job_diff_counts": {
                item["job"]: {
                    "diff_count": item["actual_diff_count"],
                    "file_count": item["actual_file_count"],
                }
                for item in observations
            },
            "actual_vs_candidate": {
                "diff_count": len(diffs(selected_actual, candidate_fp)),
                "diffs": diffs(selected_actual, candidate_fp),
            },
            "rewritten_old_rev_vs_pinned": {
                "diff_count": len(diffs(rewritten, pinned_fp)),
                "diffs": diffs(rewritten, pinned_fp),
            },
            "rewritten_rev_and_policy_drift_vs_pinned": {
                "diff_count": len(diffs(policy_rewritten, pinned_fp)),
                "diffs": diffs(policy_rewritten, pinned_fp),
            },
            "policy_drift_reverse_transform": {
                "removed_ruviform_stamp_crate": "ruviform-audio-core",
                "dropped_feature_records": sorted(ADDED_FINITE_RECORDS),
            },
            "pinned_vs_candidate_files": differing_files,
            "rev_json_paths_by_file": {
                rel: rev_paths(selected["job_dir"], rel) for rel in differing_files
            },
        }
    print(json.dumps(result, ensure_ascii=False, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
