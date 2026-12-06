# derived-move-warm-gap — append-only investigation record

- **Frozen registration:** `f2bbfb9dfffb7814153e570f72a9ea38e3ad5e7c` (`registration.md`, SHA-256 `f4e06c4a…c8887`).
- **Pre-timing code & Stage A0/A1 checkpoint:** `27f014ebd07cfdd09b5153dfeb2a7886435f5304`.
- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` (`a0692452`) via `bench/wikidata.py` (with `bzip2 -dc` shim for absent `lbzip2`; libbzip2 oracle and corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` bind).
- **Hardware:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1`.

## 1. Stage A0 — Exact theory and adversarial bounds (`theory_ff1.py`, `data/theory_ff1.json`)

1. **Universal termination theorem:** For any bijection `π` on `[0, k)` with `B_0` base bands, any
   strict-interior cut rule (`s_x < p < s_x + len_x`) for `ff ≤ 1` (`c(x) ≤ 1`) terminates in at
   most `k − B_0` splits, because each split strictly increases `B = |S| ≤ k`.
2. **Sharp worst-case dichotomy against `d = 1`:**
   - **Family 1** (`B_0 = 4, k = 2w + 1`): `d = 1` needs `0` splits (`B = 4`); `ff1_left` blows up
     to `B = 2w − 1 = k − 2`, and `ff1_minc`, `ff1_slack`, `ff1_d1_then_slack` all blow up to
     `B = 2w − 3 = k − 4` (`509` bands at `k = 513`), while `ff1_right` terminates in `2` splits (`B = 6`).
   - **Family 1R** (reverse-order mirror, `B_0 = 4, k = 2w + 1`): `ff1_right` blows up to `B = k − 2`,
     while `ff1_left`, `ff1_minc`, `ff1_slack`, `ff1_d1_then_slack` terminate at `B = 6`.
   - **Family 1+1R** (glued two-sided family, `B_0 = 8, k = 4w + 2`): **all five** 1-step local greedy
     policies (`ff1_left`, `ff1_right`, `ff1_minc`, `ff1_slack`, `ff1_d1_then_slack`) blow up
     simultaneously to `Θ(k)` bands (`2w + 5` or `2w + 3`: `515–517` bands at `k = 1026`, `64.6× B_0`),
     whereas `d = 1` stays at `B = 8` (`0` splits) AND an explicit constant-size `ff ≤ 1` refinement
     exists at `B = 12` (`4` splits for all `w`, verified `max_c ≤ 1`).
   - **Random single-cycle search (`k = 256, B_0 ≤ 6`, 1,500 trials):** worst `d = 1` is `1.50× B_0`
     (`6 → 9`), whereas greedy `ff ≤ 1` reaches `9.75×–20.00× B_0`.

## 2. Stage A1 — Held-out Wikidata `ff ≤ 1` band-inflation census (`data/part_a_census.tsv`)

Exactness before census: `405/405` synthetic (15 fixtures × 27 arms), `2,000/2,000` seeded random
bijections (`500 × 4` policies + `d = 1` bitset), `116/116` bitset == `BTreeMap` band-count identity,
`464/464` held-out decodes + exhaustive per-row move check — **0 failures**.

Control: `116` held-out blocks, `k = 2,831,933`, `r_D = 741,399`, `packed_edges = 11,328,176 B`,
`0.75×` byte gate = `8,496,132 B`; prior `d = 1`: `B_d1 = 984,452` (`1.3278× r_D`), `move_d1_p64`:
`B_p64 = 991,409` (`1.3372× r_D`, `7,937,304 B = 0.7007× packed`).

| Policy | `B_ff1` | `B / r_D` | `B_max` | `routing_B` | `× packed` | Splits | `zcasc%` | Walk `ff 0/1` | A-BYTE gate (`≤ 0.75×`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `ff1_left` | `1,200,870` | `1.6197×` | `17,725` | `9,612,992` | `0.8486×` | `459,471` | `57.12%` | `71.44% / 28.56%` | FAIL |
| `ff1_minc` | `1,187,084` | `1.6011×` | `17,730` | `9,502,704` | `0.8389×` | `445,685` | `58.35%` | `71.36% / 28.64%` | FAIL |
| `ff1_slack` | `1,098,740` | `1.4820×` | `16,348` | `8,795,952` | `0.7765×` | `357,341` | `63.70%` | `69.84% / 30.16%` | FAIL |
| **`ff1_d1_then_slack`** | **`1,039,000`** | **`1.4014×`** | **`15,912`** | **`8,318,032`** | **`0.7343×`** | **`297,601`** | **`43.61%`** | **`68.49% / 31.51%`** | **PASS (`-178,100 B`)** |

**A-BYTE PASS** on `ff1_d1_then_slack`: two-phase `d = 1` (`243,053` splits, `O(B_0)` guaranteed)
followed by slack-interval `ff ≤ 1` (`54,548` additional splits) clears `≤ 0.75×` with only `+47,591`
bands (`+4.80%`) above `move_d1_p64` and `B_max = 15,912 < 65,536`. This activates `v4e_move_ff1_bitset`
in Part B per `registration.md`.

## 3. Disassembly audit (`data/disasm_audit.txt`, `data/native_hotloop_disasm.txt`)

Static instruction counts (`objdump -d`, baseline / native):
- `consume_flat_c32_1lane`: `351/375` insns, `4/2` shifts, `3/3` ands, `4/4` `set/cmov/adc`.
- `consume_move_d1_p64`: `517/528` insns, `15/15` shifts, `8/8` ands, `8/8` `set/cmov/adc`.
- `consume_move_d1_p64src`: `524/541` insns, `15/15` shifts, `8/8` ands, `8/8` `set/cmov/adc`.
- `consume_move_ff1_src`: `507/521` insns, `13/13` shifts, `0/0` ands, `6/6` `set/cmov/adc`.
- `consume_move_ff1_struct_src`: `502/507` insns, `7/7` shifts, `0/0` ands, `6/6` `set/cmov/adc`.

In the native `OutsideMeeting` hot loop of `consume_move_ff1_struct_src`, the entire band-transition
critical path is 3 instructions (`movzwl 0x4(%rax,%r10,8),%r14d`; `cmp 0x6(%rax,%r10,8),%r15w`;
`sbb $-1,%r14`), with `r` updated off the critical path (`add 0x2(%rax,%r10,8),%r15w`), zero shifts,
and zero masks.

## 4. Part A baseline run 1 (VOID — retained)

- `data/part_a_baseline_run1_void_*`: 812/812 decode exactness PASS. Host loadavg `3.22–3.28` on
  2 vCPUs due to concurrent sibling census processes. `packed_edges` warm spread `2.2931`
  (`22.423..51.419 ms`, VOID), cold spread `2.1501` (`36.136..77.695 ms`, VOID). Retained unmodified.

## 5. Part B exactness and phase census (`data/part_b_phase_census.tsv`)

Exactness gate PASS (0 failures across all 3 paid move arms: `v4e_move_d1_btree`,
`v4e_move_d1_bitset`, `v4e_move_ff1_bitset`):
- `15/15` routing fixtures, `14/14` crate synthetic fixtures, `24/24` guard blocks (identical
  decline decisions to `v4e_bands_rle_u8`: 8/8 runs declined, 8/8 text exact, 8/8 random declined),
  `233/233` primary Wikidata blocks, plus exhaustive per-row move check on `116/116` held-out blocks.
- Band/split counts inside `v4e` match Part A to the exact integer: `v4e_move_d1_btree` =
  `v4e_move_d1_bitset` = `991,409` bands (`250,010` splits, `7,937,304 B`); `v4e_move_ff1_bitset` =
  `1,039,000` bands (`297,601` splits, `8,318,032 B`).
- Single-pass sub-phase census (under host load, descriptive): `v4e_move_d1_btree` `balance+pack` =
  `948.6 + 92.3 = 1,040.9 ms`; `v4e_move_d1_bitset` `balance+pack` = `48.3 + 20.5 = 68.8 ms`
  (`~15×` faster than `BTreeMap`, `+1,361 KiB/blk` reusable scratch); `v4e_move_ff1_bitset`
  `balance+pack` = `84.3 + 19.0 = 103.3 ms` (`+1,443 KiB/blk` reusable scratch).

## 6. Addendum A (frozen before callgrind and remaining wall-time runs)

At `19:09Z` three concurrent sibling processes occupy the shared 2-vCPU devbox (`loadavg 5.5–6.3`).
To obtain load-invariant mechanistic evidence alongside the registered wall-time runs (which are
still executed honestly under `registration.md`'s validity rule and never rescued by paired ratios):

1. Run `valgrind --tool=callgrind --cache-sim=yes` on the **already-compiled baseline binaries**
   (code commit `27f014eb`, zero code edits) over all 116 held-out Wikidata blocks to record exact
   deterministic retired instructions (`Ir`) and simulated L1d/LL data misses (`Dr`, `Dw`, `D1mr`,
   `D1mw`, `DLmr`, `DLmw`) per consumer function (Part A, all 7 arms) and per constructor/sink
   function (Part B: `v4e_bands_rle_u8`, `v4e_move_d1_btree`, `v4e_move_d1_bitset`,
   `v4e_move_ff1_bitset`).
2. Execute the remaining registered wall-time runs (Part A baseline retry, Part A native + retry if
   VOID; Part B baseline + native + retry if VOID) and report every cell's exact validity (`VALID`
   or `VOID`) transparently. Callgrind instruction/cache counts provide exact mechanistic attribution
   only; wall-time decision rules (`A-G1`, `A-G2`, `B-NET`) require valid wall-time cells.
