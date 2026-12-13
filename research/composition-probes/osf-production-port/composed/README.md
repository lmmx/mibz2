# OSF × incremental discovery inside the fully paid pool (composed i9 run)

Part of `decoder-composition--osf-production-port`. Registered before any physical timing.

## Question

Two physical runs on 13 December each relieved a different part of PSHL's cost on Wikidata ×4:

- [`pshl-flat-tour-i9`](../../pshl-flat-tour-i9/README.md) (#3213): `OSF` cut wall to 0.8563× and
  DRAM by 9.7%, with peak RSS unchanged.
- [`pshl-memory-relief`](../../pshl-memory-relief/README.md): incremental block discovery cut peak RSS
  from 97.0 to 81.5 MiB and DRAM by 0.39 GB per decode at a 2W window, with its 10-thread wall
  unresolved. At the stock 4W window (PI4) it was near-neutral on wall: 0.9926× PSHL, and
  1.0061 [0.9954, 1.0168] against its own control.

The owner's brief asks whether **reduced worker scratch plus incremental block discovery jointly
relieve PSHL's memory costs**. This run answers it on today's `src/`, with `OSF` as compiled code
(the `out-scratch-flat` port) and discovery as `pooled_inc::decode_pooled_levers` at both of its windows (PI4 and PI2).

## Arms

A factorial, every arm the same [`driver.rs`](driver.rs) (`pshl-flat-tour-i9`'s driver plus one
switch) built from the pin's `src/` with identical flags (baseline x86-64, `opt-level=3`, one
codegen unit, fat LTO, `pooled-division`):

| arm | Open | discovery |
|---|---|---|
| `S` | stock | stock pool (PSHL on today's decoder): **baseline** |
| `SI` | stock | incremental, 4W window (PI4): reference |
| `SI2` | stock | incremental, 2W window (PI2): reference |
| `OSF` | `out-scratch-flat` | stock pool |
| `OSFI` | `out-scratch-flat` | incremental, 4W window: **joint candidate** |
| `OSFI2` | `out-scratch-flat` | incremental, 2W window: **joint candidate** |

## Contract and per-arm rule

`pshl-flat-tour-i9/physical.py`'s, imported unchanged, with these arms:
- exactness against libbzip2 and damaged-input parity with `S`, both gating each arm;
- 12 paired rounds over Wikidata ×4 at 10 (primary), 4 and 20 threads, and the four guards;
- an idle-corrected IMC panel;
- the same VOID conditions;
- per arm (every arm but `S`): PAID-WIN, WIN-WITH-COST, PAID-LOSS or UNRESOLVED against `S`, and
  the base rule's leader comparison between paid winners among `SI2`, `OSF`, `OSFI` and `OSFI2`
  (descriptive; the advance below decides);
- `build.log` keeps every rustc invocation's output, so a failed build leaves its reason.

## Frozen joint readout (`physical.py joint`)

On the primary cell, each joint candidate against `OSF` (`OSFI`/`OSF`, `OSFI2`/`OSF`) and each
discovery lever alone against `S` (`SI`/`S`, `SI2`/`S`), as paired ratios. Both windows are needed:
`pshl-memory-relief`'s RSS relief came from the 2W window, its near-neutral wall from the 4W one,
and a cloud screen of the first draft (4W only) showed no RSS relief at 4W.

- **RELIEVES** if the median peak RSS ratio is ≤ 0.95, or the IMC bytes ratio is ≤ 0.95, **and**
  the wall interval's upper bound is < 1.02.
- **COSTS** if the wall interval is wholly above 1 without that relief.
- Otherwise **NEUTRAL**.

**Advance:**
- Among `OSFI` and `OSFI2`, the faster on the primary cell of those that are PAID-WIN and
  RELIEVE against `OSF`.
- Otherwise `OSF` if it is PAID-WIN (a physical replication of #3213 on the `src/` port).
- Otherwise the faster PAID-WIN joint candidate.
- Otherwise none.

The advanced arm is the candidate for off-Wikidata confirmation before any C6 step. One attempt; no
unchanged rerun of a VALID result.

**Budget:** six arms against `pshl-flat-tour-i9`'s eight, so about three quarters of its 6 minutes
on the i9: `expect=15m`, cap 30 minutes.

**Cloud screen of the first draft** (4 arms, 4-vCPU VM, 3 workers, 5 rounds; harness check, not
evidence): every arm exact (24/24 decodes) with identical damaged replies (48/48); the grid,
scorer, joint readout and advance ran end to end. `SI`'s peak RSS ratio was 1.000, so the 2W
arms were added before registration.

**Pre-registration review** (6321406965, FIT TO QUEUE) found two minor defects, fixed before any
physical data:
- `SI2` had no per-arm verdict;
- a failed build would have left no rustc output in the bundle.

It also noted that `SI`/`S` and `SI2`/`S` compare the whole `pooled_inc` path with `pooled.rs`,
not discovery alone. `OSFI`/`OSF` is unaffected.

## Result (i9, 13 December 18:53Z): VALID; `OSF` advances

Bundle `osf-pshl-composed/run-20261213T185355Z.tar.gz` on the evidence branch (evidence commit
a77fc281, SHA-256 b1c3ae05…9798fd, verified), receipts
`receipts/bench-osf-pshl-composed/20261213T185350Z-d773975be6ff/` (exit 0), clean i9-10900K checkout
at the pin. The grid is complete: 504 timed children, 36 exact decodes, 48 damaged replies, 18 IMC
readings. No arm was disqualified. The frozen `physical.py score`, re-run offline from a clean
checkout of the pin, reproduces [`results/i9/outcome.txt`](results/i9/outcome.txt) byte for byte.

Primary cell, Wikidata ×4 at 10 threads; `S` (PSHL on today's decoder) ran 152.67 ms:

| arm | verdict | wall ms | wall/S [95%] | CPU | peak RSS | IMC | 4T | 20T |
|---|---|---|---|---|---|---|---|---|
| `OSF` | **PAID-WIN** | **130.69** | **0.8582 [0.8457, 0.8708]** | 0.853 | 0.992 | **0.886** | 0.861 | 0.894 |
| `OSFI` | PAID-WIN | 131.15 | 0.8595 [0.8524, 0.8667] | 0.857 | 0.987 | 0.907 | 0.864 | 0.882 |
| `OSFI2` | PAID-WIN | 140.74 | 0.9350 [0.9073, 0.9636] | 0.870 | **0.798** | **0.820** | 0.883 | **0.842** |
| `SI` | UNRESOLVED | 151.53 | 0.9929 [0.9848, 1.0011] | 0.993 | 0.981 | 0.983 | 0.994 | 0.991 |
| `SI2` | PAID-LOSS | 170.59 | 1.1077 [1.0780, 1.1383] | 1.018 | 0.810 | 0.921 | 1.015 | 0.958 |

The guards are within 0.960–1.019 for every arm.

**Joint readout (frozen):**

| comparison | verdict | wall [95%] | peak RSS | IMC |
|---|---|---|---|---|
| `OSFI`/`OSF` | NEUTRAL | 1.0016 [0.9864, 1.0170] | 0.992 | 1.024 |
| `OSFI2`/`OSF` | COSTS | 1.0895 [1.0564, 1.1238] | **0.806** | 0.926 |
| `SI`/`S` | NEUTRAL | 0.9929 [0.9848, 1.0011] | 0.981 | 0.983 |
| `SI2`/`S` | COSTS | 1.1077 [1.0780, 1.1383] | 0.810 | 0.921 |

The leader is `OSF`. `OSFI` is tied with it (1.0016 [0.9864, 1.0170]), and `OSFI2` is behind
(1.0895 [1.0564, 1.1238]). **Advance: `OSF`.**

**Reading.**
- **`OSF` replicates on the `src/` port, repair included.** It measured 0.8582× here against
  #3213's overlay at 0.8563×, 6.42 GB/s, with DRAM −11.4% and peak RSS unchanged.
- **The joint question has a definite answer: the two levers relieve different memory costs, and
  they do not combine for free.**
  - **The scratch side.** `OSF`'s reduced worker scratch removes DRAM traffic at no RSS cost.
  - **Discovery at 4W.** Incremental discovery at the stock window adds nothing to it, in RSS or
    in traffic.
  - **Discovery at 2W.** At the narrow window it cuts peak RSS by 19% and traffic by a further 7%
    on top of `OSF`, and `OSFI2` is the only arm below PSHL in both (RSS 0.80×, DRAM 0.82×). But
    it costs 9% wall at 10 threads.
  - **The narrow window under oversubscription.** At 20 threads the same arm is the fastest
    measured (0.842× PSHL against `OSF`'s 0.894×). The narrow window's wall cost depends on the
    thread count: it hurts when workers equal cores and helps when they oversubscribe.
- **What this implies for adoption.** At 10 threads, `OSF` with the stock window stays the
  adoption candidate. A window chosen by thread count, narrow only when oversubscribed, is the
  justified next lever. It would be a distinct experiment, not a rerun.

## Running it

Workstation: `just submit bench-osf-pshl-composed` at the ready pin. Cloud screen (no physical
verdict): `python3 -B research/composition-probes/osf-production-port/composed/physical.py run DIR --vm`.
