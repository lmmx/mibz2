#!/usr/bin/env python3
"""Run interleaved alternating fresh-subprocess matched benchmarks across staged arms.
Must be invoked inside `/tmp/mibz2-antigravity-1001-heavy.lock`."""
import argparse
import hashlib
import json
import pathlib
import subprocess
import sys


def sha256(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--stage-dir", required=True)
    ap.add_argument("--corpus", required=True)
    ap.add_argument("--copies", type=int, default=4)
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--rounds", type=int, default=9)
    ap.add_argument("--arms", default="Q,M1,P0,M1P,M1_L12")
    ap.add_argument("--out", required=True)
    ap.add_argument("--manifest", required=True)
    ap.add_argument("--expected-len", default="838800784")
    ap.add_argument("--expected-hash", default="7c8f9ec6c34a311e")
    args = ap.parse_args()

    stage = pathlib.Path(args.stage_dir)
    corpus = pathlib.Path(args.corpus)
    arms = [a.strip() for a in args.arms.split(",") if a.strip()]
    out_path = pathlib.Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    manifest_path = pathlib.Path(args.manifest)
    manifest_path.parent.mkdir(parents=True, exist_ok=True)

    bins = {a: stage / a / "target/release/examples/oscp" for a in arms}
    for a, b in bins.items():
        if not b.is_file():
            sys.exit(f"missing binary for arm {a}: {b}")

    manifest = {
        "corpus": str(corpus),
        "corpus_sha256": sha256(corpus),
        "copies": args.copies,
        "workers": args.workers,
        "rounds": args.rounds,
        "arms": {a: sha256(b) for a, b in bins.items()},
    }
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")

    with out_path.open("w") as fout:
        for r in range(args.rounds):
            order = arms if (r % 2 == 0) else list(reversed(arms))
            for a in order:
                cmd = [
                    str(bins[a]),
                    "bench",
                    str(corpus),
                    str(args.copies),
                    str(args.workers),
                    "1",
                    a,
                    str(args.expected_len),
                    str(args.expected_hash),
                ]
                res = subprocess.run(cmd, check=True, capture_output=True, text=True)
                lines = [ln for ln in res.stdout.splitlines() if ln.strip().startswith("{")]
                if len(lines) != 1:
                    sys.exit(f"unexpected output from {a} round {r}: {res.stdout!r}")
                row = json.loads(lines[0])
                row["round"] = r
                fout.write(json.dumps(row) + "\n")
                fout.flush()
            print(f"round {r + 1}/{args.rounds} done (W={args.workers})", flush=True)


if __name__ == "__main__":
    main()
