"""Validate all four compiled children against the registered cooperative grid and live scorer."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import score
import test_score


def _compiled_cache_dir():
    pin = subprocess.check_output(["git", "-C", str(score.ROOT), "rev-parse", "HEAD"], text=True).strip()
    rustc_vv = subprocess.check_output(["rustc", "-vV"], cwd=score.ROOT, text=True)
    # Match child.sh's exact printf '%s\n' "$pin" "$(cd "$root" && rustc -vV)" "${RUSTFLAGS:-}" "${CARGO_ENCODED_RUSTFLAGS:-}"
    payload = "\n".join(
        [
            pin,
            rustc_vv.rstrip("\n"),
            os.environ.get("RUSTFLAGS", ""),
            os.environ.get("CARGO_ENCODED_RUSTFLAGS", ""),
        ]
    ) + "\n"
    stamp = hashlib.sha256(payload.encode()).hexdigest()
    return score.ROOT / "target" / f"deferred-tour-i9-{stamp}", pin


def _verify_live_compiled_children(plan):
    cache, pin = _compiled_cache_dir()
    corpus = "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"
    templates = {}
    for arm in score.ARMS:
        exe = cache / f"{arm}-child"
        if not exe.is_file():
            raise ValueError(f"missing compiled child binary {exe}")
        out = subprocess.check_output(
            [str(exe), "child", arm, "10", corpus], cwd=score.ROOT, text=True
        ).strip()
        rec = json.loads(out)
        if rec.get("err"):
            raise ValueError(f"live child {arm} failed: {rec['err']}")
        if rec.get("hash") != score.EXPECTED_HASHES["text"]:
            raise ValueError(f"live child {arm} hash mismatch: {rec.get('hash')}")
        if "last_byte_s" in rec:
            raise ValueError(f"unexpected last_byte_s on whole-output child {arm}")
        templates[arm] = rec
    with tempfile.TemporaryDirectory() as td:
        bundle = test_score.build_synthetic_bundle(td, plan, pin, templates_by_arm=templates)
        by_file = score.verify(bundle, plan, pin)
        rep = score.report(by_file)
        if "VERDICT:" not in rep:
            raise ValueError("missing VERDICT in end-to-end score report")
    print(f"live child -> score.verify() end-to-end PASS for arms={','.join(score.ARMS)}")


def main():
    plan = json.loads(score.REG.read_bytes())
    score.coop.validate(plan)
    problems = score.cm.validate_measure(plan)
    if problems:
        raise ValueError(problems)
    m = plan["measure"]
    for path, digest in m["builds"].items():
        if hashlib.sha256(Path(path).read_bytes()).hexdigest() != digest:
            raise ValueError(f"stale external executable {path}")
    score.cm.prepare_batch(plan)
    for batch in range(plan["batches"]):
        rounds = score.cm.batch_rounds(plan, batch)
        argv = [
            m["ab"],
            "validate",
            "run",
            "target/deferred-tour-validation.jsonl",
            "--arms",
            ",".join(m["arms"]),
            "--threads",
            ",".join(map(str, m["threads"])),
            "--rounds",
            str(len(rounds)),
            "--round-start",
            str(rounds.start),
            *m["args"],
            *m["files"],
        ]
        subprocess.run(argv, check=True)
    _verify_live_compiled_children(plan)
    env = dict(os.environ)
    env["PYTHONPATH"] = str(score.HERE)
    subprocess.run(
        [sys.executable, "-B", "-m", "unittest", str(score.HERE / "test_score.py")],
        check=True,
        env=env,
    )


if __name__ == "__main__":
    main()
