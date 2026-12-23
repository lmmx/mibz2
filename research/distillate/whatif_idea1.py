"""Moonshot idea 1, "write output once" (2 MB pages prepared ahead, writes that bypass the cache,
the checksum kept in registers), priced on Open's settled walk with the projectors' existing
what-if options, against the fixed per-output-byte cost step 4 found the VM prediction missing.
No i9 time, no new projector code. Research only.

    python3 whatif_idea1.py DUMPS SOURCE OUT.tsv

Per Open block (DUMPS from recorder/distill_dump_driver.rs `all`), one worker, warm (--passes 2),
on the i9 model and on the VM model, the latency projector's t_mem under four logs:
- base: the walk as recorded;
- free_out: `--scale out=0/1`, every access to the output buffer moved onto one line: writes that
  cost nothing in the caches (bypassing them, no read for ownership, no eviction of the walk's
  own lines) and rereads that always hit L1. The cache-side ceiling of the idea's write path;
- no_settle: `--only` every stage but `settle`: the 8 KiB settlement pass (quartet filter and
  CRC over what was just written) gone, as a checksum computed in registers while spelling
  would remove its rereads (an upper bound: settlement also expands RLE1 runs in place);
- both: the two together.
t_ins (4.857 instructions a record at four a cycle, as step 4) is given for the base and for the
log without settlement's records, a proxy only: settlement's records are wide vector loads, so
its share of instructions is likely larger than its share of records.
2 MB pages change no cache line in these models (neither has a TLB); their gain (no 4 KiB
faults or page walks on the output) is outside the walk's distillate and is not priced here.
"""

import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
DIST = HERE / "target/release/distillate"
PROJ = HERE.parent / "projectors/target/release/projectors"
STAGES_NO_SETTLE = "anchor,chase,page,restore,spell,long,evac,grow"
MACHINES = {"i9": 4.9, "vm": 3.5}
PER_RECORD, WIDTH = 4.857, 4


def est(machine, log, *opts):
    p = subprocess.run([PROJ, "latency", "--machine", machine, "--passes", "2", *opts, str(log)], capture_output=True, text=True, check=True).stdout
    t = float(re.search(r"^estimate\t\d+ cycles \(([\d.]+) us", p, re.M).group(1))
    settle = next((l.split("\t") for l in p.splitlines() if l.startswith("settle\t")), None)
    return t, (int(settle[1]) + int(settle[2])) if settle else 0


def one(args):
    dumps, source, b, tmp = args
    log = Path(tmp) / f"b{b}.dstl"
    r = subprocess.run([DIST, "walk", Path(dumps) / f"block{b}.walk", Path(dumps) / f"block{b}.out", log, source], capture_output=True, text=True, check=True)
    f = r.stdout.split("\t")
    m, out_bytes, recs = int(f[2]), int(f[11]), int(f[12])
    row = [b, m, out_bytes, recs]
    for mach, ghz in MACHINES.items():
        base, settle_recs = est(mach, log)
        free, _ = est(mach, log, "--scale", "out=0/1")
        nos, _ = est(mach, log, "--only", STAGES_NO_SETTLE)
        both, _ = est(mach, log, "--only", STAGES_NO_SETTLE, "--scale", "out=0/1")
        ti = recs * PER_RECORD / WIDTH / ghz / 1e3
        ti_nos = (recs - settle_recs) * PER_RECORD / WIDTH / ghz / 1e3
        row += [base, free, nos, both, ti, ti_nos]
    log.unlink()
    return row


def main(dumps, source, out):
    blocks = sorted(int(p.stem[5:]) for p in Path(dumps).glob("block*.walk"))
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(3) as ex:
        rows = list(ex.map(one, [(dumps, source, b, tmp) for b in blocks]))
    cols = ["block", "m", "out_bytes", "records"]
    for mach in MACHINES:
        cols += [f"{mach}_{c}" for c in ("base_us", "free_out_us", "no_settle_us", "both_us", "t_ins_us", "t_ins_no_settle_us")]
    lines = ["# Moonshot idea 1 priced on Open's settled walk: whatif_idea1.py (t_mem estimates, one worker, warm; see the script's docstring).", "\t".join(cols)]
    for r in rows:
        lines.append("\t".join(str(x) if isinstance(x, int) else f"{x:.1f}" for x in r))
    n = len(rows)
    for i, mach in enumerate(MACHINES):
        o = 4 + 6 * i
        mean = lambda k: sum(r[o + k] for r in rows) / n  # noqa: E731
        base, free, nos, both, ti, tin = (mean(k) for k in range(6))
        lines.append(
            f"# {mach}: mean over {n} blocks, t_mem base {base:.1f} us, free_out {free:.1f} ({free - base:+.1f}), no_settle {nos:.1f} ({nos - base:+.1f}), "
            f"both {both:.1f} ({both - base:+.1f}); t_ins {ti:.1f} -> {tin:.1f} without settlement's records; "
            f"mean of per-block max(t_mem, t_ins) {sum(max(r[o], r[o + 4]) for r in rows) / n:.1f} -> {sum(max(r[o + 3], r[o + 5]) for r in rows) / n:.1f}"
        )
    Path(out).write_text("\n".join(lines) + "\n")
    print("\n".join(lines[-2:]))


if __name__ == "__main__":
    main(*sys.argv[1:4])
