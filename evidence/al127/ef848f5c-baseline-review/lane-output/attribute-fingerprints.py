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

NEW_REV = "ef848f5c12a7b31a86c4c8a7196c22a1517a1f11"
OLD_REV = "e4c9f6f0715da3ac479f8c437d21a021327e51da"
ID1 = "IN-0000000000000000000001"
ID2 = "IN-0000000000000000000002"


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
    result = {"cells": {}, "new_rev": NEW_REV, "old_rev": OLD_REV}

    for job_dir in sorted(p for p in snapshot_root.iterdir() if p.name.startswith("JOB-")):
        metadata = job_dir / "inputs" / ID1 / "metadata.json"
        if not metadata.exists():
            continue
        container = json.loads(metadata.read_text(encoding="utf-8"))["container"]
        cell = cell_by_container[container]
        original_job = str(PureWindowsPathJoin(scratch_root, "jobs", job_dir.name))
        fixture = str(PureWindowsPathJoin(scratch_root, f"inputs-{container}"))
        actual, _ = fingerprint_job(job_dir, original_job, fixture, scratch_root)
        rewritten, _ = fingerprint_job(job_dir, original_job, fixture, scratch_root, (NEW_REV, OLD_REV))
        candidate_fp = candidate["cells"][cell]["fingerprint"]
        pinned_fp = pinned["cells"][cell]["fingerprint"]
        differing_files = diffs(pinned_fp, candidate_fp)
        result["cells"][cell] = {
            "job": job_dir.name,
            "container": container,
            "actual_vs_candidate": {
                "diff_count": len(diffs(actual, candidate_fp)),
                "diffs": diffs(actual, candidate_fp),
            },
            "rewritten_old_rev_vs_pinned": {
                "diff_count": len(diffs(rewritten, pinned_fp)),
                "diffs": diffs(rewritten, pinned_fp),
            },
            "pinned_vs_candidate_files": differing_files,
            "rev_json_paths_by_file": {
                rel: rev_paths(job_dir, rel) for rel in differing_files
            },
        }
    print(json.dumps(result, ensure_ascii=False, indent=2, sort_keys=True))
    return 0


def PureWindowsPathJoin(*parts):
    return "\\".join(str(p).strip("\\/") for p in parts)


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
