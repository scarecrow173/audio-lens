import hashlib
import json
import sys
from pathlib import Path, PureWindowsPath

RECORD_ONLY_KEYS = {
    "duration_ms",
    "error",
    "started_at",
    "finished_at",
    "recorded_at",
    "created_at",
    "timestamp",
    "command_line",
    "working_dir",
}
ID_PREFIXES = ("JOB-", "ART-", "ALN-", "IN-")
ID_BODY_LEN = 22
QUANT_REL = 1e-9
QUANT_ABS = 1e-12


class F64(float):
    pass


def parse_float(text):
    return F64(text)


def is_id_body_char(ch):
    return ch.isascii() and ch.isalnum()


def replace_ids(text, canonical, counts):
    out = []
    i = 0
    n = len(text)
    while i < n:
        matched = None
        for prefix in ID_PREFIXES:
            if text.startswith(prefix, i) and (i == 0 or not is_id_body_char(text[i - 1])):
                start = i + len(prefix)
                end = start + ID_BODY_LEN
                if (
                    end <= n
                    and all(is_id_body_char(ch) for ch in text[start:end])
                    and (end == n or not is_id_body_char(text[end]))
                ):
                    matched = (prefix, end)
                    break
        if matched is None:
            out.append(text[i])
            i += 1
            continue
        prefix, end = matched
        raw = text[i:end]
        if raw not in canonical:
            counts[prefix] = counts.get(prefix, 0) + 1
            canonical[raw] = f"{prefix}#{counts[prefix]}"
        out.append(canonical[raw])
        i = end
    return "".join(out)


def quantize(value):
    if value != value or value in (float("inf"), float("-inf")):
        return "<nonfinite>"
    grid = max(QUANT_REL * abs(value), QUANT_ABS)
    q = round(value / grid)
    if abs(q) < 9007199254740992:
        return int(q)
    return f"q:{q}"


def normalize_value(value, canonical, counts, path_repl):
    if isinstance(value, dict):
        return {
            key: normalize_value(child, canonical, counts, path_repl)
            for key, child in value.items()
            if key not in RECORD_ONLY_KEYS
        }
    if isinstance(value, list):
        return [normalize_value(item, canonical, counts, path_repl) for item in value]
    if isinstance(value, str):
        text = replace_ids(value, canonical, counts)
        for src, dst in path_repl:
            text = text.replace(src, dst)
        return text
    if isinstance(value, F64):
        return quantize(float(value))
    return value


def fingerprint_excluded(rel):
    name = rel.rsplit("/", 1)[-1]
    return (
        name in {"video_thumbs.json", "array.json", "schema.json", "index.json"}
        or rel.startswith("export/")
        or rel.startswith("analysis/visualization/")
    )


def json_loads_distinguishing_floats(text):
    return json.loads(text, parse_float=parse_float)


def canonical_dumps(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def sha256_text(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def fingerprint_job(snapshot_job_dir, original_job_dir, fixture_dir, scratch_root, rev_rewrite=None):
    snapshot_job_dir = Path(snapshot_job_dir)
    rels = []
    for path in snapshot_job_dir.rglob("*.json"):
        rel = path.relative_to(snapshot_job_dir).as_posix()
        if not fingerprint_excluded(rel):
            rels.append(rel)
    rels.sort()

    canonical = {}
    counts = {}
    path_repl = []
    for directory, placeholder in (
        (original_job_dir, "<JOB>"),
        (fixture_dir, "<FIXTURE>"),
        (scratch_root, "<SCRATCH>"),
    ):
        path_repl.append((str(directory), placeholder))
        path_repl.append((str(directory).replace("\\", "/"), placeholder))

    out = {}
    normalized_by_rel = {}
    for rel in rels:
        text = (snapshot_job_dir / rel).read_text(encoding="utf-8")
        if rev_rewrite:
            text = text.replace(rev_rewrite[0], rev_rewrite[1])
        try:
            value = json_loads_distinguishing_floats(text)
            normalized = normalize_value(value, canonical, counts, path_repl)
            canon = canonical_dumps(normalized)
            sha = sha256_text(canon)
            normalized_by_rel[rel] = normalized
        except json.JSONDecodeError:
            sha = sha256_text(text)
        rel_norm = replace_ids(rel, canonical, counts)
        out[rel_norm] = sha
    return out, normalized_by_rel


def main(argv):
    if len(argv) != 6:
        print(
            "usage: verify-fingerprint-attribution.py <snapshot-job-dir> <original-job-dir> <fixture-dir> <scratch-root> <candidate-json>",
            file=sys.stderr,
        )
        return 2
    snapshot_job_dir, original_job_dir, fixture_dir, scratch_root, candidate_path = argv[1:]
    candidate = json.loads(Path(candidate_path).read_text(encoding="utf-8"))
    got, _ = fingerprint_job(snapshot_job_dir, original_job_dir, fixture_dir, scratch_root)
    for cell in ("pipeline/mp4", "pipeline/e2e", "pipeline/avi"):
        expected = candidate["cells"][cell]["fingerprint"]
        diffs = [key for key in set(expected) | set(got) if expected.get(key) != got.get(key)]
        print(f"{cell}: compared={len(set(expected) & set(got))} diffs={len(diffs)}")
        for key in sorted(diffs)[:30]:
            print(f"  {key}: candidate={expected.get(key)} snapshot={got.get(key)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
