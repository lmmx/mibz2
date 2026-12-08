# Synthesis, pass 42: the churn costs sleeping, not shootdowns

Deltas read since pass 41 (`86efa989`): `explore-text-shootdowns` (with its notebook and `rusage.jsonl`) and `release-0-5-21-prep`. Pass 41's own notebook was re-read cold.

## The relation: one mechanism, two meters

- **Pass 41** (`2026-11-29-synthesis-forty-first-pass/`) found that #1660's `pattern/8` loss is munmap/mmap churn of per-block buffers. It wrote that the cost is "TLB shootdowns and the threads waiting on them", but it counted context switches, not shootdowns.
- **The text-shootdowns explore** (`2026-11-29-explore-text-shootdowns/`) counted shootdowns on text, about 600 a decode at most. It priced them at "even 5 µs each", which comes to 3 ms against the 77 ms of extra text worker CPU on the i9, and so bounded the kernel memory-management route out of `fallback-walk-footprint`.

Both describe the same object: per-block buffers moving through glibc's mmap path. If pass 41's loss really were shootdowns, its cell would give a measured price per shootdown, and that price would test the explore's 5 µs.

## The run (rule frozen before any build: `rule.txt`)

The arms, corpus and harness are pass 41's: base `8904c6a9` against head `523525ab`, built separately (the binaries differ), `pattern.bz2` from `ab gen 4` (1,116 B), `ab child mibz2 T`. The run adds the delta of `/proc/interrupts`' `TLB` row around each process (`harness.py`). There were 30 shuffled rounds over arm × env × T, on a 4-vCPU VM. Rows: `rows.json`, SHA-256 `775836c6…5307`; analysis: `analyse.py` (bootstrap 95%, seed 42).

| T | env | wall head/base | Δwall ms | Δshootdowns | vol. ctxsw base → head |
|--:|---|--:|--:|--:|--:|
| 4 | default | 0.961 [0.925, 1.014] | −1.39 [−2.86, 0.48] | 10 [7, 12] | 41 → 87 |
| 4 | 4 MiB threshold | 0.974 [0.918, 1.075] | −0.88 | 0 [−2, 2] | 40 → 41.5 |
| 8 | default | **1.168 [1.046, 1.251]** | **6.44 [1.66, 9.42]** | **18 [14, 25]** | **64.5 → 129** |
| 8 | 4 MiB threshold | 1.105 [0.874, 1.224] | 3.95 [−5.48, 8.22] | −10 [−30, 14] | 61.5 → 64 |

The frozen statistic is c = Δwall / Δshootdowns at T = 8 by default: **358 µs [84, 552]**. Under the rule this is **UNRESOLVED**. Its lower end misses the 100 µs "FAILS" bar, and its upper end is far above the 20 µs "HOLDS" bar, so the explore's bound is not confirmed either. Pass 41's 8T loss reproduces (1.168 here, 1.142 there), and pinning the threshold again removes the extra shootdowns and the extra switches.

## What it means

1. **Shootdowns are not where the time goes.** Eighteen extra IPIs cannot cost 6.4 ms: an IPI costs microseconds. What doubled with the loss is voluntary context switches, threads going to sleep. On a churning munmap/mmap path, the plausible sleep is on the process's mmap lock: munmap and a moving mremap take it for writing and block every other thread's faults and mappings. That is inferred, not traced. Pass 41's mechanism stands; its wording of the cost should be "threads sleeping in the mmap path", and shootdowns are only a visible side effect.
2. **The explore's conclusion survives, its arithmetic does not.** Re-priced on the meter that tracked the loss, the explore's own rows (`rusage.jsonl`) give text about 48 voluntary switches over random at t = 8 (125 against 77) and 33 at t = 6. On `pattern` each extra switch cost about 100 µs of wall (6.44 ms / 64.5). At that rate text's excess is about 5 ms, still about 15× short of the 77 ms to explain. The kernel route stays bounded out of `fallback-walk-footprint`, by a smaller margin and for a different reason. Its L3 reading remains the live candidate.
3. **For the rescue's registration:** the churn diagnostic should be `ru_nvcsw` against base, which `ab child` already reports through `wait4`. A shootdown count would understate the effect and could even read clean while the sleeping remains (at T = 8 under the pinned threshold the shootdown delta is −10 [−30, 14]).

## Caveats

- **Machine:** a VM, not the i9. 8T oversubscribes 4 vCPUs, so a sleeper can wait on a descheduled lock holder, which inflates the cost per switch here.
- **Price per switch:** carried from `pattern` to text without being measured on text. Text's switches may have other causes, such as channel waits.
- **Not done:** no lock tracing (`perf lock`, `/proc/lock_stat` are unavailable here); one corpus for head/base.
- **Rules:** #1660's STOP stands (C2), and nothing here is adoption evidence.
