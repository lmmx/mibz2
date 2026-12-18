#!/usr/bin/env python3
"""Run exactness, malformed parity, Callgrind, and dual-build VM paired timings for zero-outq-transfer."""

import hashlib
import json
import math
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
HERE = pathlib.Path(__file__).resolve().parent
RESULTS = HERE / "results"
BINS = ROOT / "target/zot-bins"
CORPORA = ROOT / "target/corpora"

ARMS = ["stock", "arm_l", "arm_ls"]
BUILDS = ["default", "jcc32"]

# Two-sided 95% Student-t critical values by df = n - 1
T_CRIT_95 = {
    1: 12.706,
    2: 4.303,
    3: 3.182,
    4: 2.776,
    5: 2.571,
    6: 2.447,
    7: 2.365,
    8: 2.306,
    9: 2.262,
    10: 2.228,
    11: 2.201,
    12: 2.179,
    15: 2.131,
}


def gmean_ci(ratios: list[float]) -> tuple[float, float, float, int]:
    """Compute geometric mean, 95% Student-t CI on log ratios, and win count (< 1.0)."""
    n = len(ratios)
    logs = [math.log(r) for r in ratios]
    mean = sum(logs) / n
    var = sum((x - mean) ** 2 for x in logs) / (n - 1) if n > 1 else 0.0
    se = math.sqrt(var / n)
    t = T_CRIT_95.get(n - 1, 1.96)
    lo = math.exp(mean - t * se)
    hi = math.exp(mean + t * se)
    wins = sum(1 for r in ratios if r < 1.0)
    return math.exp(mean), lo, hi, wins


def median(vals: list[float]) -> float:
    """Return the median of a non-empty list of floats."""
    s = sorted(vals)
    m = len(s)
    return s[m // 2] if m % 2 == 1 else 0.5 * (s[m // 2 - 1] + s[m // 2])


def stream_sha256(cmd: list[str]) -> tuple[str, int]:
    """Run `cmd` and return the SHA-256 hex digest and byte length of stdout."""
    h = hashlib.sha256()
    n = 0
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE)
    assert proc.stdout is not None
    while True:
        chunk = proc.stdout.read(1 << 20)
        if not chunk:
            break
        h.update(chunk)
        n += len(chunk)
    rc = proc.wait()
    if rc != 0:
        sys.exit(f"command failed ({rc}): {cmd}")
    return h.hexdigest(), n


def cmd_audit_asm() -> None:
    """Disassemble Program::spell for each build/arm and count memcpy call sites."""
    RESULTS.mkdir(parents=True, exist_ok=True)
    lines = []
    for build in BUILDS:
        for arm in ARMS:
            exe = BINS / build / arm
            out = subprocess.check_output(["objdump", "-d", str(exe)], text=True)
            in_fn = False
            fn_lines = []
            for line in out.splitlines():
                if re.search(r"<.*Program.*spell.*>:", line):
                    in_fn = True
                if in_fn:
                    if line == "":
                        break
                    fn_lines.append(line)
            memcpy_calls = [ln.strip() for ln in fn_lines if "memcpy" in ln]
            lines.append(
                f"{build}/{arm}: {len(fn_lines)} insn lines, memcpy_calls={len(memcpy_calls)}"
            )
            for mc in memcpy_calls:
                lines.append(f"  {mc}")
            (RESULTS / f"asm_{build}_{arm}.txt").write_text("\n".join(fn_lines) + "\n")
    summary = "\n".join(lines) + "\n"
    (RESULTS / "asm_summary.txt").write_text(summary)
    print(summary, end="")


def cmd_verify() -> None:
    """Verify byte-exactness against bzip2 -dc and malformed-input parity across all arms."""
    RESULTS.mkdir(parents=True, exist_ok=True)
    ref = {}
    for name in ("wikidata-x4.bz2", "text-x4.bz2"):
        sha, sz = stream_sha256(["bzip2", "-dc", str(CORPORA / name)])
        ref[name] = (sha, sz)
        print(f"libbzip2 {name}: {sz} bytes, sha256={sha}")

    rows = ["build\tarm\tcorpus\tworkers\tbytes\tsha256\tmatch"]
    for build in BUILDS:
        for arm in ARMS:
            exe = BINS / build / arm
            for name in ("wikidata-x4.bz2", "text-x4.bz2"):
                ref_sha, ref_sz = ref[name]
                for w in (1, 4):
                    sha, sz = stream_sha256([str(exe), "dump", str(CORPORA / name), str(w)])
                    ok = sha == ref_sha and sz == ref_sz
                    rows.append(
                        f"{build}\t{arm}\t{name}\t{w}\t{sz}\t{sha}\t{'PASS' if ok else 'FAIL'}"
                    )
                    if not ok:
                        sys.exit(f"EXACTNESS FAIL: {build}/{arm} {name} W={w}")
    (RESULTS / "exactness.tsv").write_text("\n".join(rows) + "\n")
    print(f"exactness: {len(rows) - 1}/{len(rows) - 1} PASS against libbzip2")

    for name in ("wikidata.bz2", "text-x4.bz2"):
        baseline = subprocess.check_output(
            [str(BINS / "default" / "stock"), "malformed", str(CORPORA / name), "4"],
            text=True,
        )
        (RESULTS / f"malformed_{name}.txt").write_text(baseline)
        for build in BUILDS:
            for arm in ARMS:
                got = subprocess.check_output(
                    [str(BINS / build / arm), "malformed", str(CORPORA / name), "4"],
                    text=True,
                )
                if got != baseline:
                    sys.exit(f"MALFORMED MISMATCH: {build}/{arm} on {name}")
    print("malformed parity: 6/6 binaries identical on wikidata.bz2 and text-x4.bz2")


def parse_callgrind(cg_path: pathlib.Path) -> dict[str, int]:
    """Parse summary counters plus Program::spell and memcpy Ir from a Callgrind output file."""
    text = cg_path.read_text()
    events = None
    summary = None
    for line in text.splitlines():
        if line.startswith("events:"):
            events = line.split(":", 1)[1].strip().split()
        elif line.startswith("summary:"):
            summary = [int(x) for x in line.split(":", 1)[1].strip().split()]
    assert events and summary, f"missing summary in {cg_path}"
    d = dict(zip(events, summary))
    ann = subprocess.check_output(["callgrind_annotate", "--auto=no", str(cg_path)], text=True)
    memcpy_ir = 0
    spell_ir = 0
    for line in ann.splitlines():
        if "__memcpy" in line or "memcpy@" in line:
            m = re.match(r"^\s*([\d,]+)\s+\(", line)
            if m:
                memcpy_ir += int(m.group(1).replace(",", ""))
        if "Program" in line and "spell" in line:
            m = re.match(r"^\s*([\d,]+)\s+\(", line)
            if m:
                spell_ir += int(m.group(1).replace(",", ""))
    d["memcpy_ir"] = memcpy_ir
    d["spell_ir"] = spell_ir
    return d


def cmd_callgrind() -> None:
    """Run deterministic Callgrind on wikidata.bz2 (W=1) for all build/arm pairs."""
    RESULTS.mkdir(parents=True, exist_ok=True)
    out_bytes = 209_700_196
    hdr = (
        "build\tarm\tIr\tIr_per_B\tDr\tDw\tD1mr\tD1mw\tDLmr\tDLmw\t"
        "Bc\tBcm\tBi\tBim\tspell_Ir\tmemcpy_Ir"
    )
    rows = [hdr]
    for build in BUILDS:
        for arm in ARMS:
            exe = BINS / build / arm
            cg_file = ROOT / f"target/cg_{build}_{arm}.out"
            if cg_file.exists():
                cg_file.unlink()
            cmd = [
                "valgrind",
                "--tool=callgrind",
                "--cache-sim=yes",
                "--branch-sim=yes",
                f"--callgrind-out-file={cg_file}",
                str(exe),
                "verify",
                str(CORPORA / "wikidata.bz2"),
                "1",
            ]
            subprocess.run(cmd, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            d = parse_callgrind(cg_file)
            ir = d["Ir"]
            rows.append(
                f"{build}\t{arm}\t{ir}\t{ir / out_bytes:.4f}\t"
                f"{d.get('Dr', 0)}\t{d.get('Dw', 0)}\t{d.get('D1mr', 0)}\t{d.get('D1mw', 0)}\t"
                f"{d.get('DLmr', 0)}\t{d.get('DLmw', 0)}\t{d.get('Bc', 0)}\t{d.get('Bcm', 0)}\t"
                f"{d.get('Bi', 0)}\t{d.get('Bim', 0)}\t{d.get('spell_ir', 0)}\t{d.get('memcpy_ir', 0)}"
            )
            print(rows[-1], flush=True)
    (RESULTS / "callgrind_wikidata.tsv").write_text("\n".join(rows) + "\n")


def cmd_time(rounds: int = 9) -> None:
    """Run N interleaved paired VM rounds (plus 1 warmup) across default and jcc32 builds."""
    RESULTS.mkdir(parents=True, exist_ok=True)
    cells = [
        ("wikidata-x4.bz2", 4),
        ("wikidata-x4.bz2", 1),
        ("text-x4.bz2", 4),
    ]
    orders = [
        ["stock", "arm_l", "arm_ls"],
        ["arm_l", "arm_ls", "stock"],
        ["arm_ls", "stock", "arm_l"],
        ["arm_ls", "arm_l", "stock"],
        ["stock", "arm_ls", "arm_l"],
        ["arm_l", "stock", "arm_ls"],
    ]
    summary_lines = []
    for build in BUILDS:
        for corpus, workers in cells:
            tag = f"{build}_{corpus.replace('.bz2', '')}_w{workers}"
            raw_path = RESULTS / f"raw_{tag}.jsonl"
            records = []
            for r in range(-1, rounds):
                order = orders[max(r, 0) % len(orders)]
                for arm in order:
                    exe = BINS / build / arm
                    out = subprocess.check_output(
                        [str(exe), "time", str(CORPORA / corpus), str(workers)],
                        text=True,
                    ).strip()
                    rec = json.loads(out)
                    rec["round"] = r
                    rec["build"] = build
                    rec["arm"] = arm
                    rec["corpus"] = corpus
                    records.append(rec)
            raw_path.write_text("\n".join(json.dumps(x) for x in records) + "\n")

            by_arm_round = {a: {} for a in ARMS}
            for rec in records:
                if rec["round"] >= 0:
                    by_arm_round[rec["arm"]][rec["round"]] = rec

            summary_lines.append(f"=== {tag} (N={rounds}) ===")
            for arm in ARMS:
                recs = [by_arm_round[arm][r] for r in range(rounds)]
                med_api = median([x["api_s"] * 1000.0 for x in recs])
                med_cpu = median([x["cpu_s"] for x in recs])
                med_usr = median([x["user_s"] for x in recs])
                med_sys = median([x["sys_s"] for x in recs])
                med_flt = int(median([x["minflt"] for x in recs]))
                med_rss = median([x["rss_kb"] / 1024.0 for x in recs])
                if arm == "stock":
                    summary_lines.append(
                        f"  {arm:6s}: api={med_api:7.2f} ms  cpu={med_cpu:.4f}s "
                        f"(u={med_usr:.4f} s={med_sys:.4f})  flt={med_flt}  rss={med_rss:.1f} MiB"
                    )
                else:
                    r_api = [
                        by_arm_round[arm][r]["api_s"] / by_arm_round["stock"][r]["api_s"]
                        for r in range(rounds)
                    ]
                    r_cpu = [
                        by_arm_round[arm][r]["cpu_s"] / by_arm_round["stock"][r]["cpu_s"]
                        for r in range(rounds)
                    ]
                    r_usr = [
                        by_arm_round[arm][r]["user_s"] / by_arm_round["stock"][r]["user_s"]
                        for r in range(rounds)
                    ]
                    ga, loa, hia, wa = gmean_ci(r_api)
                    gc, loc, hic, wc = gmean_ci(r_cpu)
                    gu, lou, hiu, wu = gmean_ci(r_usr)
                    summary_lines.append(
                        f"  {arm:6s}: api={med_api:7.2f} ms ({ga:.4f} [{loa:.4f},{hia:.4f}] {wa}/{rounds})  "
                        f"cpu={med_cpu:.4f}s ({gc:.4f} [{loc:.4f},{hic:.4f}] {wc}/{rounds})  "
                        f"usr={med_usr:.4f}s ({gu:.4f} [{lou:.4f},{hiu:.4f}] {wu}/{rounds})  "
                        f"flt={med_flt}  rss={med_rss:.1f} MiB"
                    )
            print("\n".join(summary_lines[-4:]), flush=True)
    (RESULTS / "vm_timing_summary.txt").write_text("\n".join(summary_lines) + "\n")


if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "all"
    if mode in ("asm", "all"):
        cmd_audit_asm()
    if mode in ("verify", "all"):
        cmd_verify()
    if mode in ("callgrind", "all"):
        cmd_callgrind()
    if mode in ("time", "all"):
        n = int(sys.argv[2]) if len(sys.argv) > 2 else 9
        cmd_time(n)
