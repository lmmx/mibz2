"""Write the two registrations: `plans.py`. validate.py refuses files that differ from these."""
import hashlib
import json
from itertools import product

import arms
import score

HERE = "research/composition-probes/inmem-lifecycle-consolidation"
CHILD = f"{HERE}/i9/child.sh"
MADE = f"{HERE}/i9/wikidata-x4.made"


def digest(path):
    return hashlib.sha256((arms.ROOT / path).read_bytes()).hexdigest()


def plan(roles, question, rule, note, prediction, arm_names, threads, files, batches, rounds, seconds, budget):
    return {
        "schema": 2,
        "purpose": "comparative-development",
        "investigation": "decoder-composition--inmem-lifecycle-consolidation",
        "investigation_budget_seconds": 7200,
        "roles": roles,
        "question": question,
        "decision_rule": rule,
        "note": note,
        "compiler": arms.COMPILER,
        "jcc32": arms.JCC32,
        "prediction": prediction,
        "sources": {f"{HERE}/i9/{n}": digest(f"{HERE}/i9/{n}") for n in ("arms.py", "cell.rs", "score.py")}
        | {"research/retained-rank-transfer/clock.rs": arms.CLOCK_SHA},
        "batches": batches,
        "rounds_per_batch": rounds,
        "warmups": 1,
        "batch_seconds": seconds,
        "budget_seconds": budget,
        "measure": {
            "ab": "target/release/examples/ab",
            "prepare": ["cargo", "build", "--release", "--example", "ab", "--locked"],
            "arms": [f"{a}@{CHILD}" for a in arm_names],
            "threads": threads,
            "files": files,
            "args": ["--settle", "0", "--unpinned", "--prespin-ms", "100", "--sysfs-state"],
            "settle": {"seconds": 60, "interval": 1},
            "telemetry": False,
            "regime": {"equal": ["env.cpus_allowed", "env.cores", "env.core_cpus", "env.cpu_quota.state",
                                 "env.cpu_quota.cpus", "env.machine.cpufreq_driver", "env.machine.governor",
                                 "env.machine.epp", "env.machine.turbo"]},
            "builds": {CHILD: digest(CHILD)},
        },
    }


def gap():
    cells = [".".join(("v38-D", *c)) for c in product(*((f[1], f[2]) for f in score.FACTORS))]
    ends = [".".join((f"{s}-D", *c)) for s in ("rank", "stock") for c in (score.LOW, score.HIGH)]
    return plan(
        {"baseline": arms.RANK, "candidate": arms.V38},
        "At ten threads on the i9-10900K, Wikidata x4 took 94.494 ms in #3789 and 108.072 ms in 0.5.38's History. "
        "Run side by side, how much of that 13.578 ms comes back, and how does it divide between the decoder's "
        "source, the API (internal pool or public lent reader), the consumer (block ends or a hash of every byte), "
        "the process's state (warm or fresh), the CPUs (all or one a core) and the two harnesses?",
        "A measurement, not an adoption: nothing ships or is rejected on it. score.py gap, on api_s: per round "
        "differences in ms, means with a 95% t interval over 46 rounds. The gap is History's own harness, "
        "started from idle CPUs as it was, less #3789's own. It is reproduced if 13.578 lies within 2 ms of its interval; whatever it falls short is "
        "reported as not reproduced and is attributed to nothing. The parts add up to the measured gap exactly: "
        "the source at #3789's cell, each of the four factors' Shapley share over all sixteen cells of 0.5.38, and "
        "each harness less the matched cell, and History's idle start. A part is resolved if its interval excludes 0. One attempt, no repeats.",
        "Decoder-only cells (ends) and full-hash cells (hash) are different quantities and are never pooled. "
        "Neither is fresh whole-output decode_parallel. Byte identity is checked apart, by SHA-256 before the "
        "first round and by an untimed hash after every timed decode.",
        {
            "basis": "The CPU of the two archived runs (0.5.38 History 1.029 s in the reader's span, S* confirm "
                     "0.950 s) spread over ten cores for the hash; the archived medians for the source; local "
                     "four-CPU ratios for the API and state. The two harness terms and the idle start are guesses.",
            "gap_ms": 13.5,
            "parts_ms": {"decoder source, at #3789's cell": 4.1, "api": 0.2, "consumer": 7.0, "state": 0.4,
                         "cpus": 0.3, "harness at History's end": 0.8, "harness at #3789's end": 0.2,
                         "starting from idle CPUs, at History's end": 0.5},
        },
        ["history-idle", "history", "clock", *ends, *cells], [10], {MADE: digest(MADE)}, 2, 23, 1600, 3600)


def lifecycle():
    names = [f"{k}-{x}.public.{s}.fresh.own" for x, s in (("D", "ends"), ("J", "ends"), ("D", "hash"))
             for k in ("stock", "cand")]
    files = {MADE: digest(MADE)}
    for path, _ in arms.INPUTS.values():
        if path is not None:
            name = path.relative_to(arms.ROOT).as_posix()
            files[name] = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915" \
                if path == arms.WIKIDATA else digest(name)
    return plan(
        {"baseline": arms.STOCK, "candidate": arms.CAND},
        "Does one worker generation for scan and decode, with fused take and recycle, no lock for small blocks and "
        "counted wakeups, make a fresh BzReader::parallel_in_memory faster at ten unrestricted threads on the "
        "i9-10900K, with no loss at four pinned threads, under a hashing consumer, or on any other corpus?",
        "One attempt, no repeats, no extension. score.py lifecycle, on api_s: per round log(cand/stock), averaged "
        "over cycles of six rounds and over the code layouts (two for ends, one for hash), 95% t interval over eight "
        "cycles. Faster means both layouts below 1 and the interval below 1, decoder-only (ends) at ten threads, on Wikidata x4 or x1. "
        "Neither faster: STOP, and the change is dropped as a speed change. A Wikidata cell loses if its interval lies "
        "above 1 at 97.5% shared over the eight of them; another corpus if its 95% interval lies above 1 with a mean "
        "above 1.015; any cell if median peak RSS is above 1.05 of stock's and more than 4 MiB above it. A cell that "
        "neither loses nor has its upper bound within 1.015, or that loses in one layout alone, is listed as "
        "unresolved beside the verdict, and is never called level. Faster with no loss: PASS, which sends the change to the normal gates and adopts "
        "nothing itself. Faster with a loss: LOSS, for Louis.",
        "Public reader, fresh process, the dispatch as shipped: ten threads unrestricted, four pinned one a core "
        "(unrestricted, four to seven threads do not take this pool). Full-hash cells are reported apart from "
        "decoder-only ones, and neither is decode_parallel.",
        {
            "basis": "Nine fewer threads started and joined a call (0.2 to 0.3 ms), and 0.1 ms for fewer locks and "
                     "context switches, from local counts. cand/stock, api_s, both layouts.",
            "wikidata-x4 10T ends": 0.996, "wikidata-x4 10T hash": 0.997, "wikidata 10T ends": 0.990,
            "wikidata 10T hash": 0.991, "wikidata-x4 4T ends": 0.999, "wikidata 4T ends": 0.997,
            "text 10T ends": 0.98, "pattern 10T ends": 0.96, "records 10T ends": 0.98, "random 10T ends": 0.98,
            "runs 10T ends": 0.90, "onebyte 10T ends": 0.90, "verdict": "PASS on wikidata x1; x4 not resolved",
        },
        names, [4, 10], files, 4, 12, 900, 3600)


if __name__ == "__main__":
    for name, make in (("gap", gap), ("lifecycle", lifecycle)):
        score.PLANS[name].write_text(json.dumps(make(), indent=2) + "\n")
