#!/usr/bin/env python3
"""Phase 3: Revisit the Python lent-block reader (py-blocks) backed by the Phase 2 pool.

Compares fresh-process interleaved streaming delivery:
- py-file (8W stream control: mibz2.BZ2Reader(io.BytesIO(data), 8))
- py-blocks (9W pool cell: _lent.forced_pool(data, 10, 9))
Both with a real streaming consumer (Digest / length check) across wikidata, text, text-x8,
and genuinely held-out corpora.
"""
import bz2
import hashlib
import io
import json
import math
import resource
import statistics
import subprocess
import sys
import time
from pathlib import Path


def run_sample(arm: str, path: str) -> dict:
    import _lent
    import mibz2

    data = Path(path).read_bytes()
    d = _lent.Digest()
    t0 = time.perf_counter_ns()
    c0 = time.process_time_ns()
    n = 0
    chunks = 0
    if arm == "py_file_8":
        with mibz2.BZ2Reader(io.BytesIO(data), 8) as r:
            while chunk := r.read(sys.maxsize):
                d.update(chunk)
                n += len(chunk)
                chunks += 1
            if not r.verified:
                raise RuntimeError("py_file_8 not verified")
    elif arm == "py_blocks_9":
        with _lent.forced_pool(data, 10, 9) as blocks:
            for chunk in blocks:
                d.update(chunk)
                n += len(chunk)
                chunks += 1
            if not blocks.verified:
                raise RuntimeError("py_blocks_9 not verified")
    elif arm == "py_blocks_4":
        with _lent.Blocks(data, 4) as blocks:
            for chunk in blocks:
                d.update(chunk)
                n += len(chunk)
                chunks += 1
            if not blocks.verified:
                raise RuntimeError("py_blocks_4 not verified")
    else:
        raise ValueError(arm)
    cpu_ns = time.process_time_ns() - c0
    wall_ns = time.perf_counter_ns() - t0
    ru = resource.getrusage(resource.RUSAGE_SELF)
    vmhwm_kib = ru.ru_maxrss
    for line in Path("/proc/self/status").read_text().splitlines():
        if line.startswith("VmHWM:"):
            vmhwm_kib = int(line.split()[1])
            break
    return {
        "arm": arm,
        "wall_ms": wall_ns / 1e6,
        "cpu_ms": cpu_ns / 1e6,
        "minflt": ru.ru_minflt,
        "rss_mib": vmhwm_kib / 1024.0,
        "bytes": n,
        "chunks": chunks,
        "digest": d.finish(),
    }


def verify_all(corpora: list[tuple[str, str, Path]]) -> dict[str, tuple[int, str]]:
    import _lent
    import mibz2

    verified = {}
    for group, name, path in corpora:
        data = path.read_bytes()
        expected = bz2.decompress(data)
        exp_sha = hashlib.sha256(expected).hexdigest()
        # Compare chunk-by-chunk against py-file and against libbzip2
        with mibz2.BZ2Reader(io.BytesIO(data), 8) as f_reader:
            with _lent.forced_pool(data, 10, 9) as b_reader:
                at = 0
                d_b = _lent.Digest()
                for chunk in b_reader:
                    f_chunk = f_reader.read(sys.maxsize)
                    assert chunk == f_chunk, f"{name}: chunk mismatch at byte {at}"
                    assert chunk == expected[at : at + len(chunk)], f"{name}: bytes mismatch at {at}"
                    d_b.update(chunk)
                    at += len(chunk)
                assert at == len(expected), f"{name}: length {at} != {len(expected)}"
                assert f_reader.read(sys.maxsize) == b"", f"{name}: extra bytes in file reader"
                assert f_reader.verified and b_reader.verified, f"{name}: not verified"
        verified[name] = (len(expected), d_b.finish())
        print(f"VERIFY OK {group:<4} {name:<15} bytes={len(expected):>10,} sha256={exp_sha[:16]}")
    return verified


def gmean_ratio(xs, ys):
    logs = [math.log(max(x, 1e-6) / max(y, 1e-6)) for x, y in zip(xs, ys)]
    return math.exp(statistics.mean(logs))


def main():
    if len(sys.argv) >= 2 and sys.argv[1] == "sample":
        print(json.dumps(run_sample(sys.argv[2], sys.argv[3])))
        return

    diag_dir = Path(sys.argv[1])
    held_dir = Path(sys.argv[2])
    rounds = int(sys.argv[3]) if len(sys.argv) > 3 else 5

    corpora = [
        ("diag", "wikidata", diag_dir / "wikidata.bz2"),
        ("diag", "text", diag_dir / "text.bz2"),
        ("diag", "text-x8", diag_dir / "text-x8.bz2"),
        ("held", "src_rs", held_dir / "heldout_src_rs.bz2"),
        ("held", "src_rs_x4", held_dir / "heldout_src_rs_x4.bz2"),
        ("held", "docs_md", held_dir / "heldout_docs_md.bz2"),
        ("held", "random", held_dir / "heldout_random.bz2"),
        ("held", "json_struct_x4", held_dir / "heldout_json_struct_x4.bz2"),
        ("held", "mixed", held_dir / "heldout_mixed.bz2"),
    ]

    verified = verify_all(corpora)
    print()
    print(
        f"{'set':<4} {'corpus':<15} | {'pyfile8':>8} {'pyblk9':>8} {'b9/f8_w':>7} | "
        f"{'f8_cpu':>7} {'b9_cpu':>7} {'b9/f8_c':>7} | {'f8_rss':>6} {'b9_rss':>6} {'dRSS':>6}"
    )
    print("-" * 104)

    rows = []
    for group, name, path in corpora:
        rf, rb = [], []
        exp_len, exp_dig = verified[name]
        for r in range(rounds):
            order = ("py_file_8", "py_blocks_9") if r % 2 == 0 else ("py_blocks_9", "py_file_8")
            got = {}
            for arm in order:
                out = subprocess.check_output(
                    [sys.executable, __file__, "sample", arm, str(path)], text=True
                )
                row = json.loads(out.strip())
                assert row["bytes"] == exp_len and row["digest"] == exp_dig, f"mismatch {name} {arm}"
                got[arm] = row
            rf.append(got["py_file_8"])
            rb.append(got["py_blocks_9"])

        wf = statistics.median(x["wall_ms"] for x in rf)
        wb = statistics.median(x["wall_ms"] for x in rb)
        cf = statistics.median(x["cpu_ms"] for x in rf)
        cb = statistics.median(x["cpu_ms"] for x in rb)
        rssf = statistics.median(x["rss_mib"] for x in rf)
        rssb = statistics.median(x["rss_mib"] for x in rb)
        wr = gmean_ratio([x["wall_ms"] for x in rb], [x["wall_ms"] for x in rf])
        cr = gmean_ratio([x["cpu_ms"] for x in rb], [x["cpu_ms"] for x in rf])
        print(
            f"{group:<4} {name:<15} | {wf:8.2f} {wb:8.2f} {wr:7.3f} | "
            f"{cf:7.1f} {cb:7.1f} {cr:7.3f} | {rssf:6.1f} {rssb:6.1f} {rssb - rssf:+6.1f}"
        )
        rows.append({
            "group": group, "corpus": name,
            "py_file_8_wall_ms": round(wf, 3), "py_blocks_9_wall_ms": round(wb, 3),
            "wall_ratio": round(wr, 4),
            "py_file_8_cpu_ms": round(cf, 1), "py_blocks_9_cpu_ms": round(cb, 1),
            "cpu_ratio": round(cr, 4),
            "py_file_8_rss_mib": round(rssf, 2), "py_blocks_9_rss_mib": round(rssb, 2),
        })

    out_json = Path(__file__).resolve().parent / "phase3_python_results.json"
    out_json.write_text(json.dumps(rows, indent=2) + "\n")
    print(f"\nSaved {out_json}")


if __name__ == "__main__":
    main()
