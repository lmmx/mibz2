# Fresh contiguous output on the ten-core decoder

**Status** — executable research proposal, independently checked by
separate programs. No second-reviewer approval, physical result, dispatch
or production change. Decoder 0.5.39 at cb1d3f1be. The public contract
remains a newly owned contiguous `Vec<u8>` or the exact original error.

**Finding.** The 838,800,784-byte x4 output already fits the first
962,315,200-byte lazy request. The baseline call spent a median 8.05 µs
requesting storage and 7.67 µs shrinking it. Every result occupied
204,786 private dirty base pages in the separate VM snapshots. The
large removable work was repeated initialization of intermediate storage
when short jobs took it away, and, on different inputs, late growth
after a large prefix was written. Neither change makes the returned
pages disappear.

|four-worker fresh VM calls|base|candidate|what changed|
|---|---:|---:|---|
|x4 handoff charge|151.24 MB|15.65 MB|R releases short payloads by value and bounds pending entries to 40|
|x4 process minor faults|211,804|210,581|R saved 0.58% of the total|
|d1200 handoff charge|94.11 MB|10.19 MB|R on distinct blocks|
|trail explicit growth traffic|148.65 MB|0|G avoided moving 74,324,000 prefix bytes|
|trail process minor faults|83,464|64,103|G avoided late relocation|
|trail allocation plus growth|146.59 ms|5.55 µs|G trades a larger lazy request for one epoch|

Medians of nine calls per cell, decimal MB. The handoff charge includes
actual fill lengths and conservative charges for queue movement, array
initialization and extra copies. It excludes the required result stores.
No IMC counter was available on this VM. The x4 handoff saved CPU in
only five pairs. G did not trigger on x4, lost CPU on alerts and spent
223 MB of extra address space on decoy. The joint build was measured
separately. There is no defensible i9 time saving to quote yet.

## Read or verify

1. [Prior experiments and STOPs](PRIOR.md), [initial rule](RULE.md),
   [oracle and historical prices](RECOVERY.md).
2. Eleven paid variants in five iterations, including failures.
   [Park and hint](R1.md) → [exchange and prefix](R2.md) →
   [inline publication](R3.md) → [bounded handoff and coverage](R4.md)
   → [actual composition](R5.md). All [patches](patches) stay here.
3. [Held-out rule](CONFIRM.md), [results and counterexamples](RESULT.md),
   [page accounting and allocation refusal](RESIDENCY.md),
   [review](REVIEW.md), [raw receipts](results).
4. [Executable qualification proposal](QUALIFICATION.md). A2 lost
   on time despite removing a large fill, and i9 reads rose. **Measure traffic and faults first**
   before spending the larger paired timing grid. No run is authorized
   by this directory.

From this directory, Python 3.11+ needs only the standard library to
replay the VM decisions, finite queue model and scorer tests.

```sh
python3 -B verify.py
```

In the full Git checkout, fetch the historical pins as described in
[PRIOR.md](PRIOR.md). After the offline builds in QUALIFICATION.md,
run the extended check below. It rebuilds all traced source *trees*,
verifies method hashes at the rehearsal commit and independently applies
the frozen candidate patches. No benchmark occurs during verification.

```sh
python3 -B verify.py --git --builds /tmp/transfer-builds
```

## Recreate the development screens if needed

Use a new external directory and the verified preparation from
QUALIFICATION.md. This is the complete historical grid, including the
rejected alternatives. New runs do not replace the archived verdicts.
No destination is shared between calls.

```sh
work=$(mktemp -d)
export RUSTUP_TOOLCHAIN=1.99.1 CARGO_NET_OFFLINE=true
bash iterate.sh "$work" base park hint slack exchange prefix envelope inline64 inline192 ring coverage ring+coverage
python3 -B - "$work" /tmp/transfer-inputs <<'PY'
import subprocess, sys
from pathlib import Path
from ledger_check import SCHEDULE
work = Path(sys.argv[1])
for label, (count, names, arms) in SCHEDULE.items():
    paths = [f"{a}={work / ('ring+coverage' if a == 'joint' else a)}" for a in arms.split()]
    subprocess.run([sys.executable, "-B", "screen.py", sys.argv[2], work / (label+".jsonl"),
                    str(count), names.replace(" ", ","), *paths], check=True)
PY
python3 -B confirm.py "$work/held.jsonl"
```

The development executable forces the same guarded budget attempt with
four workers on the quota-bound VM. The physical proposal instead calls
the unchanged public entry once per fresh process at ten requested
workers and includes natural fallback. Both compare the live Vec with
independent bytes, mutate it and time its disposal separately.
