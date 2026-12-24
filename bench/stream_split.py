"""Frozen i9-10900K probe: byte-aligned stream heads as scan-free split points (multistream-head-split).

Registration: docs/notebook/2026-11-30-multistream-head-split-registration.md (frozen before data).

The probe runs examples/stream_split_oracle.rs on the i9, pairing the split on c compute threads
with `decode_parallel(c - 1)` (c - 1 workers plus the scanner), every round, on synthetic multistream
re-encodings of a pinned text corpus and of the pinned Wikidata x4 wall input, and records the
shipped `decode_parallel(k)` sweep k = 1..9 and one traced attribution pass of examples/occupancy.rs.

    python3 bench/stream_split.py OUT_DIR            # the registered run (i9 only)
    python3 bench/stream_split.py OUT_DIR --smoke    # a small local run of the same code path

The verdict is judged only on text ms400k at c = 10 (PASS / STOP / NARROW); everything else is
recorded. A failed prerequisite writes VOID.
"""

import bz2
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))

from text_knee import (  # noqa: E402
    InvalidRun,
    check_baseline_env,
    check_machine,
    materialize_panel_commit,
    materialize_wikidata,
    output,
    save,
    sha256_file,
)

ROOT = Path(__file__).resolve().parents[1]
REGISTRATION = "docs/notebook/2026-11-30-multistream-head-split-registration.md"

# The commit whose src/, tests/, examples/ and README.md make `ab gen`'s text corpus as the
# VM explore read it (docs/notebook/2026-11-29-explore-multistream-head-split.md, master 67389e87).
TEXT_COMMIT = "67389e879ec57cdc64a969b70cad1ecfb159af13"
TEXT_SCALE = 8
TEXT_REPEAT = 4
TEXT_RAW_BYTES = 31_287_422
# The VM explore's files, reproduced bit for bit (its SHA-256 prefixes 9e62a6d4 and 1b389828).
FROZEN = {
    "textx4-ms400k": {
        "piece": 400_000,
        "sha256": "9e62a6d4db8ab04aca27b7669235a11155ff8177fe9cdea08f3c288e5853f5a7",
        "bytes": 20_674_662,
    },
    "textx4-ms900k": {
        "piece": 900_000,
        "sha256": "1b3898282a5dff6e764094cf1c617261204648d230450fd8a8f8457b47729d69",
        "bytes": 19_075_854,
    },
}
WIKIDATA_PIECE = 400_000
WIKIDATA_MS400K = {
    "sha256": "f93fbd93b48a141d309be25f3be53bdcb36d1990c45eaa45aa4d758530af9568",
    "bytes": 54_414_935,
    "streams": 2098,
}

THREADS = (2, 4, 6, 8, 10)
SWEEP = (1, 2, 3, 4, 5, 6, 7, 8, 9)
OCC_THREADS = (1, 3, 5, 7, 9)  # decode_parallel(c - 1) for each c in THREADS
ROUNDS = 9
OCC_ROUNDS = 3
PER_THREAD = 8
GATE_FILE = "textx4-ms400k"
STOP_FILES = ("textx4-ms400k", "textx4-ms900k")
GATE_C = 10
PASS_HI = 0.85
STOP_LO = 0.95


def text_corpus(repo, commit=TEXT_COMMIT, scale=TEXT_SCALE):
    """`tests/common/mod.rs::corpora`'s text corpus at `commit`, rebuilt from its blobs."""

    def blobs(directory):
        listing = output("git", "ls-tree", f"{commit}:{directory}", cwd=repo).splitlines()
        return sorted(line.split("\t", 1)[1] for line in listing if line.split()[1] == "blob")

    def blob(path):
        return subprocess.check_output(["git", "cat-file", "blob", f"{commit}:{path}"], cwd=repo)

    text = bytearray()
    for directory in ("src", "tests", "examples"):
        for name in blobs(directory):
            text += blob(f"{directory}/{name}")
    text += blob("README.md")
    one = bytes(text)
    i = 0
    while len(text) < 3_000_000 * scale:
        text += f"\n-- copy {i} --\n".encode()
        text += one
        i += 1
    return bytes(text)


def _compress(piece):
    return bz2.compress(piece, 9)


def multistream(raw, piece, path, jobs):
    """One libbzip2 -9 stream per `piece` raw bytes, concatenated; deterministic per piece."""
    pieces = [raw[i : i + piece] for i in range(0, len(raw), piece)]
    with concurrent.futures.ProcessPoolExecutor(max_workers=jobs) as pool:
        streams = list(pool.map(_compress, pieces, chunksize=4))
    with Path(path).open("wb") as dest:
        for s in streams:
            dest.write(s)
    return len(pieces)


def build(checkout, tmp):
    """The oracle (and windows) without research features; occupancy with `trace`, apart."""
    check_baseline_env()
    bins = {}
    plain = Path(tmp) / "target-plain"
    traced = Path(tmp) / "target-trace"
    for target, extra, names in (
        (plain, [], ("stream_split_oracle", "windows")),
        (traced, ["--features", "trace"], ("occupancy",)),
    ):
        cmd = ["cargo", "build", "--release", "--locked", *extra]
        for n in names:
            cmd += ["--example", n]
        subprocess.run(
            cmd, cwd=checkout, env={**os.environ, "CARGO_TARGET_DIR": str(target)}, check=True
        )
        for n in names:
            dst = Path(tmp) / "bin" / n
            dst.parent.mkdir(exist_ok=True)
            shutil.copy2(target / "release/examples" / n, dst)
            bins[n] = dst
    return bins


def order_interval(values):
    """Median and the distribution-free interval of the median of n = 9: x(2) and x(8), ~96%."""
    v = sorted(values)
    n = len(v)
    if n != ROUNDS:
        raise InvalidRun(f"expected {ROUNDS} paired rounds, got {n}")
    return {"median": v[n // 2], "lo": v[1], "hi": v[n - 2], "n": n}


def median(values):
    v = sorted(values)
    return v[len(v) // 2]


def analyse(raw_lines, files, rounds=ROUNDS):
    """Per file and c: paired split/parallel ratios by round; the sweep's medians."""
    by = {}
    for line in raw_lines:
        r = json.loads(line)
        by.setdefault(r["file"], []).append(r)
    out = {}
    for f in files:
        rows = by.get(f + ".bz2", [])
        cells = {}
        for c in THREADS:
            split = {
                r["round"]: r["ms"] for r in rows if r["kind"] == "split" and r["threads"] == c
            }
            par = {
                r["round"]: r["ms"] for r in rows if r["kind"] == "parallel" and r["threads"] == c
            }
            if sorted(split) != list(range(rounds)) or sorted(par) != list(range(rounds)):
                raise InvalidRun(
                    f"{f} c={c}: missing paired rounds (split {sorted(split)}, parallel {sorted(par)})"
                )
            ratios = [split[i] / par[i] for i in range(rounds)]
            cells[str(c)] = {
                "split_ms": median(split.values()),
                "parallel_ms": median(par.values()),
                "parallel_threads": c - 1,
                "ratio": order_interval(ratios) if rounds == ROUNDS else {"median": median(ratios)},
            }
        sweep = {}
        for k in SWEEP:
            ms = [r["ms"] for r in rows if r["kind"] == "sweep" and r["threads"] == k]
            if len(ms) != rounds:
                raise InvalidRun(f"{f} sweep k={k}: {len(ms)} rounds")
            sweep[str(k)] = median(ms)
        best_k = min(sweep, key=sweep.get)
        top = cells[str(GATE_C)]
        out[f] = {
            "cells": cells,
            "sweep_ms": sweep,
            "best_shipped": {"k": int(best_k), "ms": sweep[best_k]},
            "split_c10_over_best_shipped": top["split_ms"] / sweep[best_k],
        }
    return out


def verdict(results):
    gate = results[GATE_FILE]["cells"][str(GATE_C)]["ratio"]
    if gate["hi"] <= PASS_HI:
        return (
            "PASS",
            f"{GATE_FILE} c={GATE_C}: split/decode_parallel(9) upper bound {gate['hi']:.3f} <= {PASS_HI}",
        )
    los = {f: results[f]["cells"][str(GATE_C)]["ratio"]["lo"] for f in STOP_FILES}
    if all(lo >= STOP_LO for lo in los.values()):
        return "STOP", "lower bounds " + ", ".join(
            f"{f} {lo:.3f}" for f, lo in los.items()
        ) + f" all >= {STOP_LO}"
    return (
        "NARROW",
        f"{GATE_FILE} c={GATE_C} interval [{gate['lo']:.3f}, {gate['hi']:.3f}]; neither PASS nor STOP",
    )


def occupancy_attribution(path, cells_parallel_ms):
    """S, W/k and L = wall - max(S, W/k) from the traced timeline (attribution only, ungated)."""
    d = json.loads(Path(path).read_text())
    rows = []
    for r in d["results"]:
        t = r["threads"]
        tl = r.get("timeline") or {}
        if not tl.get("complete_rounds"):
            rows.append({"threads": t, "complete": False})
            continue
        span = tl["span_s"] * 1e3
        s_ms = tl["s.reading"] * span
        wk_ms = tl["w.decoding"] * span
        off_walls = [
            float(x["line"].split("wall=")[1].split()[0]) * 1e3
            for x in d["runs"]
            if x["threads"] == t and x["mode"] == "off"
        ]
        off = median(off_walls)
        row = {
            "threads": t,
            "complete": True,
            "traced_span_ms": span,
            "S_ms": s_ms,
            "W_over_k_ms": wk_ms,
            "occupancy_off_wall_ms": off,
            "L_occupancy_ms": off - max(s_ms, wk_ms),
            "plan": next(
                (x["line"].split("plan=")[1] for x in d["runs"] if x["threads"] == t), None
            ),
        }
        par = cells_parallel_ms.get(t)
        if par is not None:
            row["decode_parallel_ms"] = par
            row["L_decode_parallel_ms"] = par - max(s_ms, wk_ms)
        rows.append(row)
    return rows


def run(out, smoke=False):
    out = Path(out)
    facts = {"registration": REGISTRATION, "smoke": smoke}
    facts["head"] = output("git", "rev-parse", "HEAD")
    facts["dirty"] = output("git", "status", "--porcelain")
    if facts["dirty"] and not smoke:
        raise InvalidRun("checkout must be clean at the ready-tagged commit")
    if not smoke:
        facts["cores"] = check_machine(out)
    facts["rustc"] = output("rustc", "-Vv")
    facts["python_bz2_libbzip2"] = getattr(bz2, "__version__", None)
    facts["loadavg_before"] = Path("/proc/loadavg").read_text().strip()
    jobs = max(1, len(os.sched_getaffinity(0)))
    with tempfile.TemporaryDirectory(prefix="stream-split-") as tmp:
        tmp = Path(tmp)
        bins = build(ROOT, tmp)
        corp = tmp / "corpora"
        corp.mkdir()
        files = {}
        if smoke:
            raw = (ROOT / "README.md").read_bytes() * 40
            for name, spec in FROZEN.items():
                p = corp / f"{name}.bz2"
                n = multistream(raw, spec["piece"] // 4, p, jobs)
                files[name] = {"path": p, "streams": n, "sha256": sha256_file(p)}
        else:
            repo = materialize_panel_commit(tmp, ROOT, TEXT_COMMIT)
            text = text_corpus(repo)
            if len(text) != TEXT_RAW_BYTES:
                raise InvalidRun(f"text corpus is {len(text)} bytes, registered {TEXT_RAW_BYTES}")
            raw = text * TEXT_REPEAT
            for name, spec in FROZEN.items():
                p = corp / f"{name}.bz2"
                n = multistream(raw, spec["piece"], p, jobs)
                digest = sha256_file(p)
                if digest != spec["sha256"] or p.stat().st_size != spec["bytes"]:
                    raise InvalidRun(
                        f"{name} SHA-256 {digest} differs from registered {spec['sha256']}"
                    )
                files[name] = {"path": p, "streams": n, "sha256": digest}
            del raw, text
            wd = materialize_wikidata(tmp, ROOT, bins["windows"])
            native = corp / "wikidatax4-native.bz2"
            shutil.copy2(wd["wall_path"], native)
            files["wikidatax4-native"] = {"path": native, "sha256": wd["wall_bz2_sha256"]}
            with bz2.open(native, "rb") as src:
                wraw = src.read()
            p = corp / "wikidatax4-ms400k.bz2"
            n = multistream(wraw, WIKIDATA_PIECE, p, jobs)
            del wraw
            digest = sha256_file(p)
            if digest != WIKIDATA_MS400K["sha256"] or p.stat().st_size != WIKIDATA_MS400K["bytes"]:
                raise InvalidRun(f"wikidatax4-ms400k SHA-256 {digest} differs from registered")
            files["wikidatax4-ms400k"] = {"path": p, "streams": n, "sha256": digest}
        facts["files"] = {k: {kk: str(vv) for kk, vv in v.items()} for k, v in files.items()}
        save(out / "facts.json", facts)

        raw_path = out / "raw.jsonl"
        rounds = 3 if smoke else ROUNDS
        for name, f in files.items():
            with (out / f"oracle-{name}.tsv").open("w") as tsv:
                subprocess.run(
                    [
                        str(bins["stream_split_oracle"]),
                        "--open",
                        "--per-thread",
                        str(PER_THREAD),
                        "--rounds",
                        str(rounds),
                        "--threads",
                        ",".join(map(str, THREADS)),
                        "--compute-matched",
                        "--sweep",
                        ",".join(map(str, SWEEP)),
                        "--raw",
                        str(raw_path),
                        str(f["path"]),
                    ],
                    stdout=tsv,
                    check=True,
                )
            if "false head" in (out / f"oracle-{name}.tsv").read_text():
                if name in STOP_FILES:
                    raise InvalidRun(f"{name}: a false stream head (fallback) on a gated file")
        results = analyse(raw_path.read_text().splitlines(), list(files), rounds)

        for name in ("textx4-ms400k", "textx4-ms900k", "wikidatax4-ms400k"):
            if name not in files:
                continue
            occ = out / f"occupancy-{name}.json"
            with (out / f"occupancy-{name}.txt").open("w") as log:
                rc = subprocess.run(
                    [
                        str(bins["occupancy"]),
                        str(files[name]["path"]),
                        "--threads",
                        ",".join(map(str, OCC_THREADS)),
                        "--rounds",
                        str(1 if smoke else OCC_ROUNDS),
                        "--out",
                        str(occ),
                    ],
                    stdout=log,
                    stderr=subprocess.STDOUT,
                    check=False,
                )
            # Attribution only: occupancy's own validity checks (a ledger bound, a perturbing
            # traced mode) are recorded with the rows, never turned into the gated verdict.
            par = {c - 1: results[name]["cells"][str(c)]["parallel_ms"] for c in THREADS}
            if occ.exists():
                results[name]["attribution"] = occupancy_attribution(occ, par)
            results[name]["occupancy_returncode"] = rc.returncode

    facts["loadavg_after"] = Path("/proc/loadavg").read_text().strip()
    save(out / "facts.json", facts)
    save(out / "results.json", results)
    if smoke:
        label, why = "SMOKE", "local smoke run; no verdict"
    else:
        label, why = verdict(results)
    lines = [f"{label}: {why}", ""]
    for name, r in results.items():
        lines.append(
            f"{name}: best shipped k={r['best_shipped']['k']} {r['best_shipped']['ms']:.1f} ms; "
            f"split(c=10)/best = {r['split_c10_over_best_shipped']:.3f}"
        )
        for c, cell in r["cells"].items():
            ratio = cell["ratio"]
            band = f" [{ratio['lo']:.3f}, {ratio['hi']:.3f}]" if "lo" in ratio else ""
            lines.append(
                f"  c={c}: split {cell['split_ms']:.1f} ms / decode_parallel({cell['parallel_threads']}) "
                f"{cell['parallel_ms']:.1f} ms = {ratio['median']:.3f}{band}"
            )
        for a in r.get("attribution", []):
            if a.get("complete"):
                lines.append(
                    f"  traced t={a['threads']}: S {a['S_ms']:.1f}, W/k {a['W_over_k_ms']:.1f}, "
                    f"L(decode_parallel) {a.get('L_decode_parallel_ms', float('nan')):.1f} ms"
                )
    (out / "verdict.md").write_text("\n".join(lines) + "\n")
    (out / "outcome.txt").write_text(f"{label}\n")
    print("\n".join(lines))


def main():
    args = sys.argv[1:]
    smoke = "--smoke" in args
    args = [a for a in args if a != "--smoke"]
    out = Path(args[0])
    try:
        run(out, smoke)
    except InvalidRun as e:
        (out / "outcome.txt").write_text(f"VOID: {e}\n")
        print(f"VOID: {e}", file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main()
