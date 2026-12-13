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
(the `out-scratch-flat` port) and discovery as `pooled_inc::decode_pooled_levers` (PI4).

## Arms

A 2×2 factorial, every arm the same [`driver.rs`](driver.rs) (`pshl-flat-tour-i9`'s driver plus one
switch) built from the pin's `src/` with identical flags (baseline x86-64, `opt-level=3`, one
codegen unit, fat LTO, `pooled-division`):

| arm | Open | discovery |
|---|---|---|
| `S` | stock | stock pool (PSHL on today's decoder): **baseline** |
| `SI` | stock | incremental, 4W window (PI4): reference |
| `OSF` | `out-scratch-flat` | stock pool |
| `OSFI` | `out-scratch-flat` | incremental, 4W window: **the joint candidate** |

## Contract and per-arm rule

`pshl-flat-tour-i9/physical.py`'s, imported unchanged, with these arms:
- exactness against libbzip2 and damaged-input parity with `S`, both gating each arm;
- 12 paired rounds over Wikidata ×4 at 10 (primary), 4 and 20 threads, and the four guards;
- an idle-corrected IMC panel;
- the same VOID conditions;
- per arm: PAID-WIN, WIN-WITH-COST, PAID-LOSS or UNRESOLVED against `S`, and the leader
  comparison between paid winners.

## Frozen joint readout (`physical.py joint`)

On the primary cell, `OSFI` against `OSF` and `SI` against `S`, as paired ratios.

- **RELIEVES** if the median peak RSS ratio is ≤ 0.95, or the IMC bytes ratio is ≤ 0.95, **and**
  the wall interval's upper bound is < 1.02.
- **COSTS** if the wall interval is wholly above 1 without that relief.
- Otherwise **NEUTRAL**.

**Advance:**
- `OSFI` if it is PAID-WIN and `OSFI`/`OSF` RELIEVES.
- Otherwise `OSF` if it is PAID-WIN (a physical replication of #3213 on the `src/` port).
- Otherwise `OSFI` if only it is PAID-WIN.
- Otherwise none.

The advanced arm is the candidate for off-Wikidata confirmation before any C6 step. One attempt; no
unchanged rerun of a VALID result.

**Budget:** four arms against `pshl-flat-tour-i9`'s eight, so about half its 6 minutes on the i9:
`expect=15m`, cap 30 minutes.

## Running it

Workstation: `just submit bench-osf-pshl-composed` at the ready pin. Cloud screen (no physical
verdict): `python3 -B research/composition-probes/osf-production-port/composed/physical.py run DIR --vm`.
