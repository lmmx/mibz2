"""Deterministic balanced benchmark runner for Grids 0–4 of streaming-parallel-entropy-reader."""

import json
import os
import subprocess
import sys
import time
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
OUT = ROOT / "target" / "streaming-parallel-entropy-reader"
CORPUS = OUT / "corpus"
RESULTS = PROBE_DIR / "results"
RESULTS.mkdir(parents=True, exist_ok=True)


def run_cmd(args, check=True):
    return subprocess.run(args, check=check, capture_output=True, text=True)


def parse_result_line(stdout: str) -> dict:
    for line in stdout.splitlines():
        if line.startswith("RESULT\t"):
            rec = {}
            for tok in line.split("\t")[1:]:
                k, v = tok.split("=", 1)
                rec[k] = v
            return rec
    raise ValueError(f"no RESULT line in output:\n{stdout}")


def driver_bin(kernel: str, diag: bool = False) -> Path:
    if diag:
        return OUT / f"driver-diag-{kernel}"
    return OUT / f"driver-{kernel}"


def run_trial(spec: dict, path: Path, diag: bool = False) -> dict:
    kernel = spec["kernel"]
    tour = "1" if kernel in ("T", "FT") else "0"
    exe = driver_bin(kernel, diag=diag)
    args = [
        str(exe),
        "run",
        spec["arch"],
        spec["io"],
        str(spec["w"]),
        str(spec["slots"]),
        str(spec["s"]),
        str(spec["kinv"]),
        str(spec["chunk_kb"]),
        str(spec["ready_mb"]),
        tour,
        str(path),
    ]
    proc = run_cmd(args)
    rec = parse_result_line(proc.stdout)
    rec["label"] = spec["label"]
    rec["kernel"] = kernel
    rec["diag"] = "1" if diag else "0"
    rec["corpus"] = path.stem
    return rec


def write_tsv(path: Path, rows: list[dict], append: bool = False):
    if not rows:
        return
    cols = list(rows[0].keys())
    mode = "a" if append and path.exists() else "w"
    with path.open(mode) as f:
        if mode == "w":
            f.write("\t".join(cols) + "\n")
        for r in rows:
            f.write("\t".join(str(r.get(c, "")) for c in cols) + "\n")


def run_grid0_exact():
    print("=== GRID 0: EXACTNESS, ADVERSARIAL FALSE-MAGIC & MALFORMED-INPUT GATE ===", flush=True)
    corpora = [
        CORPUS / "wikidata.bz2",
        CORPUS / "text.bz2",
        CORPUS / "records.bz2",
        CORPUS / "random.bz2",
        CORPUS / "runs.bz2",
        CORPUS / "pattern.bz2",
        CORPUS / "onebyte.bz2",
        CORPUS / "mixed_levels.bz2",
    ]
    for exe_name in ["test-exact-C", "test-exact-FT"]:
        exe = OUT / exe_name
        print(f"+ {exe.name} ({len(corpora)} corpora)", flush=True)
        proc = run_cmd([str(exe), *[str(c) for c in corpora]])
        print(proc.stdout.strip(), flush=True)

    # Full Wikidata x4 parity across all 5 architectures x {C, T, FT}
    manifest = json.loads((CORPUS / "manifest.json").read_text())
    expected_bytes = str(manifest["wikidata_x4"]["decoded_bytes"])
    expected_fold = str(manifest["wikidata_x4"]["expected_fold_u64"])
    wiki4 = CORPUS / "wikidata_x4.bz2"

    verify_rows = []
    for kernel in ["C", "T", "FT"]:
        for label, arch, io, w, slots, s, kinv in [
            ("bz_4w", "bz", "file", 2, 8, 1, 0),
            ("ms_s2_2w", "ms", "file", 2, 4, 2, 0),
            ("sf_2w", "sf", "file", 2, 4, 0, 0),
            ("sfg_k2_2w", "sfg", "file", 3, 6, 0, 2),
            ("p", "p", "mem", 2, 8, 0, 0),
        ]:
            spec = dict(
                label=label,
                kernel=kernel,
                arch=arch,
                io=io,
                w=w,
                slots=slots,
                s=s,
                kinv=kinv,
                chunk_kb=2048,
                ready_mb=12,
            )
            rec = run_trial(spec, wiki4)
            assert rec["bytes"] == expected_bytes, f"bytes mismatch on {kernel}/{label}: {rec}"
            assert rec["fold"] == expected_fold, f"fold mismatch on {kernel}/{label}: {rec}"
            assert rec["fallback"] == "0", f"unexpected fallback on {kernel}/{label}: {rec}"
            if kernel in ("T", "FT"):
                assert rec["tours"] == "932", f"expected 932 tours on {kernel}/{label}: {rec}"
                assert rec["visits"] == "106270324", f"visits mismatch: {rec}"
            if kernel == "FT":
                assert rec["flat_fb"] == "0", f"unexpected flat fallback: {rec}"
            verify_rows.append(rec)
            print(
                f"  VERIFY wikidata_x4 {kernel:2s} {label:10s} bytes={rec['bytes']} fold={rec['fold']} tours={rec['tours']} fb={rec['fallback']}",
                flush=True,
            )

    # Also verify all 6 guard corpora across all 5 architectures on C & FT (cross-checking h64 == bz)
    for gname in ["text", "records", "random", "runs", "pattern", "onebyte"]:
        gpath = CORPUS / f"{gname}.bz2"
        g_bytes = str(manifest[gname]["decoded_bytes"])
        ref_h64 = None
        ref_fold = None
        for kernel in ["C", "FT"]:
            for label, arch, io, w, slots, s, kinv in [
                ("bz_4w", "bz", "file", 2, 8, 1, 0),
                ("ms_s2_2w", "ms", "file", 2, 4, 2, 0),
                ("sf_2w", "sf", "file", 2, 4, 0, 0),
                ("sfg_k2_2w", "sfg", "file", 3, 6, 0, 2),
                ("p", "p", "mem", 2, 8, 0, 0),
            ]:
                spec = dict(
                    label=label,
                    kernel=kernel,
                    arch=arch,
                    io=io,
                    w=w,
                    slots=slots,
                    s=s,
                    kinv=kinv,
                    chunk_kb=2048,
                    ready_mb=12,
                )
                rec = run_trial(spec, gpath)
                assert rec["bytes"] == g_bytes, f"{gname} bytes mismatch: {rec}"
                if ref_h64 is None:
                    ref_h64 = rec["h64"]
                    ref_fold = rec["fold"]
                else:
                    assert rec["h64"] == ref_h64 and rec["fold"] == ref_fold, (
                        f"{gname} {kernel}/{label} hash mismatch: {rec}"
                    )
                verify_rows.append(rec)
        print(f"  VERIFY {gname:10s} 10/10 arch x kernel exact (bytes={g_bytes}, fold={ref_fold})", flush=True)

    write_tsv(RESULTS / "grid0_verify.tsv", verify_rows)
    print("GRID 0 COMPLETE: ALL EXACTNESS GATES PASSED", flush=True)


def run_grid1_finder(repeats: int = 11):
    print(f"=== GRID 1: FINDER MICRO-BENCHMARK (n={repeats} paired alternating rounds) ===", flush=True)
    exe = OUT / "driver-C"
    rows = []
    for name in ["wikidata_x4", "text", "records", "random", "runs"]:
        path = CORPUS / f"{name}.bz2"
        proc = run_cmd([str(exe), "finder", str(path), str(repeats)])
        lines = [l for l in proc.stdout.strip().splitlines() if l]
        hdr = lines[0].split("\t")
        for l in lines[1:]:
            d = dict(zip(hdr, l.split("\t")))
            d["corpus"] = name
            d["bytes"] = str(path.stat().st_size)
            rows.append(d)
        print(f"  DONE finder {name} ({path.stat().st_size} B)", flush=True)
    write_tsv(RESULTS / "grid1_finder.tsv", rows)


def run_grid2_primary(rounds: int = 5):
    print(f"=== GRID 2: PRIMARY FACTORIAL ON WIKIDATA x4 (n={rounds} balanced rounds) ===", flush=True)
    wiki4 = CORPUS / "wikidata_x4.bz2"
    manifest = json.loads((CORPUS / "manifest.json").read_text())
    expected_bytes = str(manifest["wikidata_x4"]["decoded_bytes"])
    expected_fold = str(manifest["wikidata_x4"]["expected_fold_u64"])

    cells = []
    # W=1 (paid single-worker tax)
    for k in ["C", "FT"]:
        cells.append(dict(label="bz_4w", kernel=k, arch="bz", io="mem", w=1, slots=4, s=1, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="sf_2w", kernel=k, arch="sf", io="mem", w=1, slots=4, s=0, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="p", kernel=k, arch="p", io="mem", w=1, slots=4, s=0, kinv=0, chunk_kb=2048, ready_mb=12))
    # W=2 (2-vCPU VM real parallel transfer)
    for k in ["C", "T", "FT"]:
        cells.append(dict(label="bz_4w", kernel=k, arch="bz", io="mem", w=2, slots=8, s=1, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="bz_2w", kernel=k, arch="bz", io="mem", w=2, slots=4, s=1, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="ms_s2_2w", kernel=k, arch="ms", io="mem", w=2, slots=4, s=2, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="sf_2w", kernel=k, arch="sf", io="mem", w=2, slots=4, s=0, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="p", kernel=k, arch="p", io="mem", w=2, slots=8, s=0, kinv=0, chunk_kb=2048, ready_mb=12))
    # W=3 (oversubscribed + phase-gate test K_inv=2)
    for k in ["C", "T", "FT"]:
        cells.append(dict(label="bz_4w", kernel=k, arch="bz", io="mem", w=3, slots=12, s=1, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="ms_s2_2w", kernel=k, arch="ms", io="mem", w=3, slots=6, s=2, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="sf_2w", kernel=k, arch="sf", io="mem", w=3, slots=6, s=0, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="sfg_k2_2w", kernel=k, arch="sfg", io="mem", w=3, slots=6, s=0, kinv=2, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="p", kernel=k, arch="p", io="mem", w=3, slots=12, s=0, kinv=0, chunk_kb=2048, ready_mb=12))
    # W=8 (PR #3097 exact 8-worker configuration: RSS, starvation, minflt, CPU)
    for k in ["C", "T", "FT"]:
        cells.append(dict(label="bz_4w", kernel=k, arch="bz", io="mem", w=8, slots=32, s=1, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="bz_2w", kernel=k, arch="bz", io="mem", w=8, slots=16, s=1, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="ms_s2_2w", kernel=k, arch="ms", io="mem", w=8, slots=16, s=2, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="ms_s3_2w", kernel=k, arch="ms", io="mem", w=8, slots=16, s=3, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="sf_2w", kernel=k, arch="sf", io="mem", w=8, slots=16, s=0, kinv=0, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="sfg_k6_2w", kernel=k, arch="sfg", io="mem", w=8, slots=16, s=0, kinv=6, chunk_kb=2048, ready_mb=12))
        cells.append(dict(label="p", kernel=k, arch="p", io="mem", w=8, slots=32, s=0, kinv=0, chunk_kb=2048, ready_mb=12))

    out_path = RESULTS / "grid2_primary.tsv"
    if out_path.exists():
        out_path.unlink()

    t_start = time.time()
    for r in range(1, rounds + 1):
        order = cells if r % 2 == 1 else list(reversed(cells))
        round_rows = []
        for c in order:
            rec = run_trial(c, wiki4)
            assert rec["bytes"] == expected_bytes and rec["fold"] == expected_fold
            rec["round"] = str(r)
            round_rows.append(rec)
        write_tsv(out_path, round_rows, append=(r > 1))
        print(
            f"  Grid 2 round {r}/{rounds} done ({len(round_rows)} trials, elapsed {time.time()-t_start:.1f}s)",
            flush=True,
        )


def run_grid2_file_and_diag(rounds: int = 3):
    print(f"=== GRID 2B: TRUE FILE-STREAMING RSS (W=8) & BZ DIAG ATTRIBUTION (n={rounds}) ===", flush=True)
    wiki4 = CORPUS / "wikidata_x4.bz2"
    manifest = json.loads((CORPUS / "manifest.json").read_text())
    expected_bytes = str(manifest["wikidata_x4"]["decoded_bytes"])
    expected_fold = str(manifest["wikidata_x4"]["expected_fold_u64"])

    # True streaming File vs whole-slice P VmHWM at W=8
    file_cells = []
    for k in ["C", "FT"]:
        file_cells.append(dict(label="bz_4w", kernel=k, arch="bz", io="file", w=8, slots=32, s=1, kinv=0, chunk_kb=2048, ready_mb=12))
        file_cells.append(dict(label="bz_2w", kernel=k, arch="bz", io="file", w=8, slots=16, s=1, kinv=0, chunk_kb=2048, ready_mb=12))
        file_cells.append(dict(label="ms_s2_2w", kernel=k, arch="ms", io="file", w=8, slots=16, s=2, kinv=0, chunk_kb=2048, ready_mb=12))
        file_cells.append(dict(label="sf_2w", kernel=k, arch="sf", io="file", w=8, slots=16, s=0, kinv=0, chunk_kb=2048, ready_mb=12))
        file_cells.append(dict(label="sfg_k6_2w", kernel=k, arch="sfg", io="file", w=8, slots=16, s=0, kinv=6, chunk_kb=2048, ready_mb=12))
        file_cells.append(dict(label="p", kernel=k, arch="p", io="file", w=8, slots=32, s=0, kinv=0, chunk_kb=2048, ready_mb=12))

    out_file = RESULTS / "grid2_file_rss.tsv"
    if out_file.exists():
        out_file.unlink()
    for r in range(1, rounds + 1):
        order = file_cells if r % 2 == 1 else list(reversed(file_cells))
        rows = []
        for c in order:
            rec = run_trial(c, wiki4)
            assert rec["bytes"] == expected_bytes and rec["fold"] == expected_fold
            rec["round"] = str(r)
            rows.append(rec)
        write_tsv(out_file, rows, append=(r > 1))
        print(f"  Grid 2B file-RSS round {r}/{rounds} done", flush=True)

    # Traced BZ diag (schedstat + JobRecv empty wait + SlotWait) across W=1,2,3,8 on C & FT
    diag_cells = []
    for k in ["C", "FT"]:
        for w in [1, 2, 3, 8]:
            diag_cells.append(dict(label="bz_4w", kernel=k, arch="bz", io="mem", w=w, slots=4 * w, s=1, kinv=0, chunk_kb=2048, ready_mb=12))
            if w in (2, 8):
                diag_cells.append(dict(label="bz_2w", kernel=k, arch="bz", io="mem", w=w, slots=2 * w, s=1, kinv=0, chunk_kb=2048, ready_mb=12))
    out_diag = RESULTS / "grid2_bz_diag.tsv"
    if out_diag.exists():
        out_diag.unlink()
    for r in range(1, rounds + 1):
        order = diag_cells if r % 2 == 1 else list(reversed(diag_cells))
        rows = []
        for c in order:
            rec = run_trial(c, wiki4, diag=True)
            assert rec["bytes"] == expected_bytes and rec["fold"] == expected_fold
            rec["round"] = str(r)
            rows.append(rec)
        write_tsv(out_diag, rows, append=(r > 1))
        print(f"  Grid 2B bz-diag round {r}/{rounds} done", flush=True)


def run_grid3_guards(rounds: int = 3):
    print(f"=== GRID 3: GUARD CORPORA SWEEP (n={rounds} balanced rounds) ===", flush=True)
    out_path = RESULTS / "grid3_guards.tsv"
    if out_path.exists():
        out_path.unlink()
    first = True
    for gname in ["text", "records", "random", "runs", "pattern", "onebyte"]:
        gpath = CORPUS / f"{gname}.bz2"
        cells = []
        for k in ["C", "FT"]:
            for w in [2, 8]:
                kinv = 1 if w == 2 else 6
                cells.append(dict(label="bz_4w", kernel=k, arch="bz", io="file", w=w, slots=4 * w, s=1, kinv=0, chunk_kb=2048, ready_mb=12))
                cells.append(dict(label="ms_s2_2w", kernel=k, arch="ms", io="file", w=w, slots=2 * w, s=2, kinv=0, chunk_kb=2048, ready_mb=12))
                cells.append(dict(label="sf_2w", kernel=k, arch="sf", io="file", w=w, slots=2 * w, s=0, kinv=0, chunk_kb=2048, ready_mb=12))
                if w == 8:
                    cells.append(dict(label="sfg_k6_2w", kernel=k, arch="sfg", io="file", w=w, slots=2 * w, s=0, kinv=kinv, chunk_kb=2048, ready_mb=12))
                cells.append(dict(label="p", kernel=k, arch="p", io="file", w=w, slots=4 * w, s=0, kinv=0, chunk_kb=2048, ready_mb=12))
        for r in range(1, rounds + 1):
            order = cells if r % 2 == 1 else list(reversed(cells))
            rows = []
            for c in order:
                rec = run_trial(c, gpath)
                rec["round"] = str(r)
                rows.append(rec)
            write_tsv(out_path, rows, append=(not first))
            first = False
        print(f"  Grid 3 guard {gname} done", flush=True)


def run_grid4_envelope(rounds: int = 3):
    print(f"=== GRID 4: STREAMING ENVELOPE SWEEP ON SF(FT) AT W=8 (n={rounds}) ===", flush=True)
    wiki4 = CORPUS / "wikidata_x4.bz2"
    manifest = json.loads((CORPUS / "manifest.json").read_text())
    expected_bytes = str(manifest["wikidata_x4"]["decoded_bytes"])
    expected_fold = str(manifest["wikidata_x4"]["expected_fold_u64"])

    cells = [
        # Chunk size sweep at slots=16, ready=12 MiB
        dict(label="chunk512k_s16_r12", kernel="FT", arch="sf", io="file", w=8, slots=16, s=0, kinv=0, chunk_kb=512, ready_mb=12),
        dict(label="chunk1m_s16_r12", kernel="FT", arch="sf", io="file", w=8, slots=16, s=0, kinv=0, chunk_kb=1024, ready_mb=12),
        dict(label="chunk2m_s16_r12", kernel="FT", arch="sf", io="file", w=8, slots=16, s=0, kinv=0, chunk_kb=2048, ready_mb=12),
        dict(label="chunk4m_s16_r12", kernel="FT", arch="sf", io="file", w=8, slots=16, s=0, kinv=0, chunk_kb=4096, ready_mb=12),
        # Slots sweep at chunk=2 MiB, ready=12 MiB
        dict(label="chunk2m_s8_r12", kernel="FT", arch="sf", io="file", w=8, slots=8, s=0, kinv=0, chunk_kb=2048, ready_mb=12),
        dict(label="chunk2m_s32_r12", kernel="FT", arch="sf", io="file", w=8, slots=32, s=0, kinv=0, chunk_kb=2048, ready_mb=12),
        # Ready cap sweep at chunk=2 MiB, slots=16
        dict(label="chunk2m_s16_r4", kernel="FT", arch="sf", io="file", w=8, slots=16, s=0, kinv=0, chunk_kb=2048, ready_mb=4),
        dict(label="chunk2m_s16_r8", kernel="FT", arch="sf", io="file", w=8, slots=16, s=0, kinv=0, chunk_kb=2048, ready_mb=8),
    ]
    out_path = RESULTS / "grid4_envelope.tsv"
    if out_path.exists():
        out_path.unlink()
    for r in range(1, rounds + 1):
        order = cells if r % 2 == 1 else list(reversed(cells))
        rows = []
        for c in order:
            rec = run_trial(c, wiki4)
            assert rec["bytes"] == expected_bytes and rec["fold"] == expected_fold
            rec["round"] = str(r)
            rows.append(rec)
        write_tsv(out_path, rows, append=(r > 1))
        print(f"  Grid 4 round {r}/{rounds} done", flush=True)


def main():
    modes = sys.argv[1:] if len(sys.argv) > 1 else ["grid0", "grid1", "grid2", "grid2b", "grid3", "grid4"]
    for m in modes:
        if m == "grid0":
            run_grid0_exact()
        elif m == "grid1":
            run_grid1_finder(11)
        elif m == "grid2":
            run_grid2_primary(5)
        elif m == "grid2b":
            run_grid2_file_and_diag(3)
        elif m == "grid3":
            run_grid3_guards(3)
        elif m == "grid4":
            run_grid4_envelope(3)
        else:
            raise SystemExit(f"unknown mode: {m}")


if __name__ == "__main__":
    main()
