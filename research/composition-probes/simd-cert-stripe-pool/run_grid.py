"""Run exactness gate, discovery micro-ledger, cert benchmark, end-to-end paid regime,
stripe-size sweep, and adversarial reconciliation benchmarks with wait4 rusage."""

import bz2
import hashlib
import os
import random
import sys
import time
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
BIN_DIR = ROOT / "target" / "simd-cert-stripe-pool"
CORPUS = ROOT / "target" / "corpus" / "wikidata.bz2"
RAW = ROOT / "target" / "corpus" / "wikidata.raw"
RES = PROBE_DIR / "results"
RES.mkdir(parents=True, exist_ok=True)

EXPECTED_BZ2_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"


def ensure_raw():
    """Verify wikidata.bz2 SHA-256 and decompress wikidata.raw once via Python bz2."""
    assert CORPUS.exists(), f"missing corpus: {CORPUS}"
    sha = hashlib.sha256(CORPUS.read_bytes()).hexdigest()
    assert sha == EXPECTED_BZ2_SHA, f"wikidata.bz2 SHA mismatch: {sha}"
    if not RAW.exists() or RAW.stat().st_size != 209_700_196:
        print("Decompressing target/corpus/wikidata.raw via stdlib bz2...", flush=True)
        RAW.write_bytes(bz2.decompress(CORPUS.read_bytes()))
    assert RAW.stat().st_size == 209_700_196


def run_child(cmd):
    """Run child binary via fork/exec + os.wait4 to capture exact rusage CPU and maxrss."""
    r_fd, w_fd = os.pipe()
    t0 = time.monotonic()
    pid = os.fork()
    if pid == 0:
        os.close(r_fd)
        os.dup2(w_fd, 1)
        os.close(w_fd)
        os.execv(str(cmd[0]), [str(x) for x in cmd])
    os.close(w_fd)
    chunks = []
    with os.fdopen(r_fd, "rb") as f:
        while True:
            b = f.read(65536)
            if not b:
                break
            chunks.append(b)
    _, status, ru = os.wait4(pid, 0)
    wall_s = time.monotonic() - t0
    out = b"".join(chunks).decode("utf-8", errors="replace").strip()
    if status != 0:
        raise RuntimeError(f"cmd failed (status={status}): {cmd}\n{out}")
    return out, {
        "ru_utime_ms": ru.ru_utime * 1e3,
        "ru_stime_ms": ru.ru_stime * 1e3,
        "ru_cpu_ms": (ru.ru_utime + ru.ru_stime) * 1e3,
        "ru_maxrss_kib": ru.ru_maxrss,
        "ru_minflt": ru.ru_minflt,
        "ru_nvcsw": ru.ru_nvcsw,
        "ru_nivcsw": ru.ru_nivcsw,
        "proc_wall_ms": wall_s * 1e3,
    }


def parse_kv(line: str) -> dict:
    """Parse space-separated KEY=VALUE tokens from driver stdout."""
    d = {}
    for tok in line.split():
        if "=" in tok:
            k, v = tok.split("=", 1)
            d[k] = v
    return d


def bin_for(mode: str) -> Path:
    return BIN_DIR / ("flat" if mode in ("F", "FT") else "expr")


def step_verify():
    print("=== STEP 1: Exactness, Adversarial, and Malformed Verification ===", flush=True)
    lines = []
    for mode in ("C", "FT"):
        out, _ = run_child([bin_for(mode), "verify", CORPUS, RAW, mode])
        print(f"[{mode}]\n{out}", flush=True)
        lines.append(f"[{mode}]\n{out}")
    (RES / "verify.txt").write_text("\n".join(lines) + "\n")


def step_cert():
    print("=== STEP 2: Header-Only Kraft-Sum Certificate Benchmark ===", flush=True)
    out, _ = run_child([BIN_DIR / "expr", "cert-bench", CORPUS, "10000"])
    print(out, flush=True)
    (RES / "cert_bench.txt").write_text(out + "\n")


def step_discover(rounds=7):
    print(f"=== STEP 3: Discovery Micro-Ledger ({rounds} randomized rounds) ===", flush=True)
    rng = random.Random(2026121215)
    finders = ["d0", "d1", "d2", "d3"]
    threads_list = [1, 2]
    cols = [
        "round",
        "finder",
        "threads",
        "bytes",
        "count",
        "hash",
        "wall_ms",
        "sched_exec_ms",
        "sched_delay_ms",
        "ru_cpu_ms",
        "ru_utime_ms",
        "ru_stime_ms",
        "gbps",
    ]
    rows = ["\t".join(cols)]
    for t in threads_list:
        for r in range(1, rounds + 1):
            order = list(finders)
            rng.shuffle(order)
            for f in order:
                out, ru = run_child([BIN_DIR / "expr", "discover", CORPUS, "4", f, str(t)])
                kv = parse_kv(out)
                row = [
                    str(r),
                    kv["finder"],
                    kv["threads"],
                    kv["bytes"],
                    kv["count"],
                    kv["hash"],
                    kv["wall_ms"],
                    kv["sched_exec_ms"],
                    kv["sched_delay_ms"],
                    f"{ru['ru_cpu_ms']:.3f}",
                    f"{ru['ru_utime_ms']:.3f}",
                    f"{ru['ru_stime_ms']:.3f}",
                    kv["gbps"],
                ]
                rows.append("\t".join(row))
        print(f"  completed discovery threads={t}", flush=True)
    (RES / "discovery.tsv").write_text("\n".join(rows) + "\n")


def step_regime(rounds=5):
    print(f"=== STEP 4: End-to-End Paid Regime ({rounds} randomized rounds) ===", flush=True)
    rng = random.Random(2026121216)
    # Architectures: (label, arch_arg, slots_mult, stripe_kb)
    archs = [
        ("bz_4w", "bz", 4, 256),
        ("bz_2w", "bz", 2, 256),
        ("pool_4w", "pool", 4, 256),
        ("simd_pool_2w", "simd_pool_3b", 2, 256),
        ("stripe_cert_2w", "stripe_cert_3b", 2, 256),
    ]
    modes = ["C", "FT"]
    workers_list = [1, 2, 3, 8]
    cols = [
        "round",
        "workers",
        "mode",
        "label",
        "wall_ms",
        "ru_cpu_ms",
        "ru_utime_ms",
        "ru_stime_ms",
        "sched_exec_ms",
        "sched_delay_ms",
        "utime",
        "stime",
        "minflt",
        "hwm_kib",
        "ru_maxrss_kib",
        "first_block_us",
        "disc_ms",
        "cert_ms",
        "cands_raw",
        "cands_cert",
        "cands_rej",
        "fast",
        "rec_lvl",
        "rec_gap",
        "w_exec_ms",
        "w_delay_ms",
        "w_wait_ms",
        "w_scan_ms",
        "w_dec_ms",
        "w_nvcsw",
        "peak_inflight",
        "stripes",
    ]
    rows = ["\t".join(cols)]
    for w in workers_list:
        for r in range(1, rounds + 1):
            combos = [(m, a) for m in modes for a in archs]
            rng.shuffle(combos)
            for mode, (label, arch_arg, sm, skb) in combos:
                out, ru = run_child(
                    [
                        bin_for(mode),
                        "run",
                        mode,
                        arch_arg,
                        str(w),
                        str(sm),
                        str(skb),
                        CORPUS,
                        "4",
                    ]
                )
                kv = parse_kv(out)
                row = [
                    str(r),
                    str(w),
                    mode,
                    label,
                    kv["wall_ms"],
                    f"{ru['ru_cpu_ms']:.3f}",
                    f"{ru['ru_utime_ms']:.3f}",
                    f"{ru['ru_stime_ms']:.3f}",
                    kv["sched_exec_ms"],
                    kv["sched_delay_ms"],
                    kv["utime"],
                    kv["stime"],
                    kv["minflt"],
                    kv["hwm_kib"],
                    str(ru["ru_maxrss_kib"]),
                    kv["first_block_us"],
                    kv["disc_ms"],
                    kv["cert_ms"],
                    kv["cands_raw"],
                    kv["cands_cert"],
                    kv["cands_rej"],
                    kv["fast"],
                    kv["rec_lvl"],
                    kv["rec_gap"],
                    kv["w_exec_ms"],
                    kv["w_delay_ms"],
                    kv["w_wait_ms"],
                    kv["w_scan_ms"],
                    kv["w_dec_ms"],
                    kv["w_nvcsw"],
                    kv["peak_inflight"],
                    kv["stripes"],
                ]
                rows.append("\t".join(row))
        print(f"  completed regime workers={w}", flush=True)
    (RES / "regime.tsv").write_text("\n".join(rows) + "\n")


def step_stripe_sweep(rounds=3):
    print(f"=== STEP 5: Stripe-Size Sweep ({rounds} randomized rounds) ===", flush=True)
    rng = random.Random(2026121217)
    stripes = [64, 128, 256, 512, 1024]
    cols = [
        "round",
        "workers",
        "stripe_kb",
        "wall_ms",
        "ru_cpu_ms",
        "hwm_kib",
        "first_block_us",
        "disc_ms",
        "w_wait_ms",
        "w_nvcsw",
        "stripes",
    ]
    rows = ["\t".join(cols)]
    for w in (2, 8):
        for r in range(1, rounds + 1):
            order = list(stripes)
            rng.shuffle(order)
            for skb in order:
                out, ru = run_child(
                    [
                        bin_for("FT"),
                        "run",
                        "FT",
                        "stripe_cert_3b",
                        str(w),
                        "2",
                        str(skb),
                        CORPUS,
                        "4",
                    ]
                )
                kv = parse_kv(out)
                rows.append(
                    "\t".join(
                        [
                            str(r),
                            str(w),
                            str(skb),
                            kv["wall_ms"],
                            f"{ru['ru_cpu_ms']:.3f}",
                            kv["hwm_kib"],
                            kv["first_block_us"],
                            kv["disc_ms"],
                            kv["w_wait_ms"],
                            kv["w_nvcsw"],
                            kv["stripes"],
                        ]
                    )
                )
    (RES / "stripe_sweep.tsv").write_text("\n".join(rows) + "\n")


def step_adversarial(rounds=3):
    print(f"=== STEP 6: Adversarial & Surgical Reconciliation ({rounds} rounds) ===", flush=True)
    rng = random.Random(2026121218)
    cases = ["planted_1000", "late_trailing_err", "level_shift"]
    archs = ["bz", "pool", "simd_pool_nocert", "simd_pool_3b", "stripe_cert_3b"]
    cols = [
        "round",
        "case",
        "arch",
        "wall_ms",
        "ru_cpu_ms",
        "ticks",
        "minflt",
        "hwm_kib",
        "cands_raw",
        "cands_cert",
        "cands_rej",
        "fast",
        "rec_lvl",
        "rec_gap",
    ]
    rows = ["\t".join(cols)]
    for case in cases:
        for r in range(1, rounds + 1):
            order = list(archs)
            rng.shuffle(order)
            for arch in order:
                out, ru = run_child(
                    [bin_for("FT"), "adversarial", "FT", arch, "3", case, CORPUS]
                )
                kv = parse_kv(out)
                rows.append(
                    "\t".join(
                        [
                            str(r),
                            case,
                            arch,
                            kv["wall_ms"],
                            f"{ru['ru_cpu_ms']:.3f}",
                            kv["ticks"],
                            kv["minflt"],
                            kv["hwm_kib"],
                            kv["cands_raw"],
                            kv["cands_cert"],
                            kv["cands_rej"],
                            kv["fast"],
                            kv["rec_lvl"],
                            kv["rec_gap"],
                        ]
                    )
                )
        print(f"  completed adversarial case={case}", flush=True)
    (RES / "adversarial.tsv").write_text("\n".join(rows) + "\n")


def main():
    ensure_raw()
    steps = set(sys.argv[1:]) or {"verify", "cert", "discover", "regime", "stripe", "adversarial"}
    if "verify" in steps:
        step_verify()
    if "cert" in steps:
        step_cert()
    if "discover" in steps:
        step_discover(rounds=7)
    if "regime" in steps:
        step_regime(rounds=5)
    if "stripe" in steps:
        step_stripe_sweep(rounds=3)
    if "adversarial" in steps:
        step_adversarial(rounds=3)


if __name__ == "__main__":
    main()
