# elimination-chain-production: the register-chain Narrow elimination in `src/`

**Verdict: STOP on the i9** (frozen rule, [i9/README.md](i9/README.md)): Wikidata 1T whole
decode 0.9928 (default) and 0.9960 (jcc32) of base, above the 0.985 stop, although the port
removed 61% of `ld_blocks.store_forward` and 1.3-1.6% of instructions
([i9/result-20261219T144016Z.txt](i9/result-20261219T144016Z.txt),
`frontier/deltas/2026-12-19-elimination-chain-production-verdict.md`). The kernel is not in
`src/`; it is kept as [port.patch](port.patch) against `f529dc4b`. Everything below is the
record of the port as built, reviewed (ACCEPT, #3741) and measured.

Claim `elimination-chain-production`. Owner direction, 19 December 2026: take the
[elimination-chain](../../../docs/journal/2026-12-19-elimination-chain.md) result (variant V6,
research branch `research/elimination-chain` at `d06cfb99`) to production under the normal
gates; a confirmed 2-3% single-thread gain is worth shipping.

This record is the port's B5 evidence (RULES.md B5), its assembly audit and copied-kernel
harness result. The i9 confirmation is `i9/` (frozen rule in [i9/README.md](i9/README.md)).

## What changed

`src/open/endpoint/out_scratch_flat.rs` only:

- `FlatSliceElim::eliminate_plain` dispatches the spiral-free elimination of the Open kernel's
  default path (`out-scratch-flat`) to `eliminate_narrow` on `Narrow` links (a little-endian
  target), and to the unchanged general loop `eliminate::<false>` otherwise. The inline-short
  path, spirals and `Wide` links are unchanged.
- `eliminate_narrow` is V6: the two live tails `x`, `y`, their widths and words in registers;
  the sentinel's two tail links and the surviving tails' widths written once at exit; links
  read and written as the `u16` halves they are (no 16-bit store feeding a 32-bit load); the
  equal-width step as one replacement of `y` by `x` on side 0; `FlatSlice::put`'s inline
  join kept in the loop and the rest (long words, a full tape) in `put_cold`, cold and by
  value, so the tape's state never has its address taken.
- The construction establishes the kernel's invariant: `node` zeroes a new node's link
  words and refuses a word starting past the tape's `limit`; `append_to` and `close` refuse
  ids at or above `nodes`.

## Safety argument (B5)

The full argument is the `# Safety (B5)` section of `eliminate_narrow`'s documentation. In
short, invariant **I**: `1 <= nodes <= 2^16`, `4 * nodes <= a.len()`, every link half of every
node below `nodes` names a node below `nodes`; `stop <= limit`, `limit + 32 <= v.len()`, and
every node's word starts at or below `limit`.

- **Established by construction.** Every link half is written by `node` (zero), `append_to`
  and `close` (ids asserted below `nodes`), or by `eliminate`/`power` (links copied from
  links). Every word is written by `node` (asserted against `limit`) or by `put` (an input,
  0, or a word at `stop <= limit`). `set_bottom`, the one writer that breaks I, runs after
  the elimination. `narrow_sound` checks I in one pass; it is a `debug_assert!` before every
  register-chain elimination in debug builds and tests, and costs about 4% of the kernel in
  release, where the construction's checks carry it.
- **Kept by the loop.** The loop dereferences node 0 and ids read from link halves only, and
  writes into link halves only 0 and ids read from link halves. The inline join reads 16
  bytes at word starts `<= limit` and writes 16 bytes at `stop` and `stop + m`, both `<= limit`
  (`end <= limit` is checked), so every access ends by `limit + 16 < v.len()`; its word
  starts at `stop <= limit`. `put_cold` is the safe `put`.
- **Aliasing.** `a` and `v` come from the two disjoint uniquely borrowed slices, untouched
  until the loop ends; `put_cold` re-borrows `v[..len]` for one call.
- **Malformed input.** A step that is empty or wider than the rows left breaks out of the
  loop before it is taken and panics after it with the general loop's message
  (`step_out_of_range`); the general loop's exits never leave rows with a whole tape, so the
  two kernels panic on the same eliminations.

## Tests

`narrow_tests` in the same file; the safe general loop `eliminate::<false>` is the oracle:

| test | what |
|---|---|
| `miri_eliminate_narrow_matches_the_general_loop` | 4000 random eliminations (60 under Miri), up to 40 nodes, widths 1 to 2^20, words inline, long and escaped (`>= FLAT_ESC`), roomy, tight and minimal tapes (the tape-full path), stale arena words past `nodes`: rows left, steps, tape failure, `stop`, tape bytes and both live lists, both ways, with every live width and word |
| `eliminate_narrow_matches_the_general_loop_at_block_sizes` | 400 eliminations of up to 9000 nodes |
| `miri_eliminate_narrow_refuses_rows_the_lists_lack` | rows beyond the lists: both kernels panic |
| `miri_narrow_sound_refuses_an_arena_outside_i` | a link half naming no node (either half, either side; the first id past the last node exactly), a word past `limit` (the first byte past exactly), or `stop` past `limit`: the check refuses |
| `miri_eliminate_plain_takes_the_register_chain_kernel` | debug builds: the shipped dispatch reaches the register-chain kernel (its check refuses an arena outside I) |
| `miri_construction_keeps_invariant_i` | over an arena of `u32::MAX`, `node` zeroes links; `node`, `append_to`, `close` refuse a bad id or word |

## Results

All on this cloud VM (Linux x86-64, Skylake-family vCPU), toolchain 1.99.1 (Miri: nightly).

- **Full suite:** `cargo test --release`, 0 failures (the library's 308 tests and every
  integration suite).
- **Miri:** the five `miri_` narrow tests pass (the dispatch test is debug-only and Miri builds
  debug, so it runs there too), under stacked borrows and under
  `-Zmiri-tree-borrows -Zmiri-strict-provenance`; `narrow_sound` is asserted on every
  elimination there.
- **Fuzz:** `examples/fuzz 900 20261219` under the `fuzz` profile (debug assertions, so
  `narrow_sound` checks I before every register-chain elimination): 106,208 cases, 0
  failures. The same profile's `bzcat` decodes `corpora/wikidata.bz2` (431 blocks, 233 of them
  Open) at 1 and 4 threads to libbzip2's SHA-256 (`3f075e30…`).
- **Mutation** ([mutate.py](mutate.py), log [mutants.txt](mutants.txt)): 57 hand mutants of
  the kernel, `NarrowArena`, the check, the dispatch and the construction's asserts. The first
  run caught 53 of 55; the two survivors were boundaries of `narrow_sound` (a `stop` past
  `limit`; a link naming exactly `nodes`), now covered by exact boundary trials, and both are
  caught, as is the step-count mutant (first written ambiguously). The dispatch mutant (`if false`) is caught by the debug-build dispatch test. Two
  mutants were left out as equivalent: dropping the `nx != 0` guard of side 1's back link
  (the write goes to `prev(0, 1)`, which the loop never reads and the exit overwrites) and
  writing the sentinel's width at exit when a tail is node 0 (that width is the sentinel's
  own, loaded from it).
- **Clippy** (release and debug, all targets) and `cargo fmt --check`: clean.

## Assembly audit (production caller)

`target/release/examples/ab` (fat LTO, one codegen unit): `eliminate_narrow` stays out of
line, defined once, called once (from `induced_out_scratch_flat_with`). 319 instructions, a
104-byte frame (`sub rsp, 0x68`), 48 `rsp` references (most in the prologue, epilogue and the
cold calls), 13 16-bit link loads (`movzx …, WORD PTR`), 23 16-bit link stores, and no 32-bit
load of a link word; the inline join's 16-byte copies are `movups`. Calls: two entry-assert
panics, `put_cold`, `step_out_of_range`. `narrow_sound` is absent. The research V6 compiled
standalone has 253 instructions and a 72-byte frame; the difference is the entry asserts, the
exit flush through `&mut self` and the panic path.

## Copied-kernel harness

The research screen (`research/elimination-chain` d06cfb99's `elim-screen`, 233 Open
Wikidata blocks, 2,668,970 steps) with arm **P**: `narrow_sound`, `eliminate_narrow`,
`NarrowArena` and `put_cold` extracted verbatim from this file ([harness/](harness/):
`main.rs.patch`, `extract.py`, `mkp.sh`). P is exact against the verbatim safe arm A on every
block (rows, steps, tape bytes, final lists). 41 rotated rounds, one pinned vCPU:

| build | A median | V6/A paired | P/A paired | P/V6 paired |
|---|---|---|---|---|
| default | 39.09 ms | 0.740 | 0.746 | 1.008 |
| jcc32 | 38.48 ms | 0.751 | 0.777 | 1.038 |

([harness/screen-default.txt](harness/screen-default.txt),
[harness/screen-jcc32.txt](harness/screen-jcc32.txt); the jcc32 run was noisier, A spanning
29.7-50.5 ms, and an earlier jcc32 run of the same code gave P/V6 1.015.) The production
kernel keeps 22-25% of the research kernel's 25-26% cut. With elimination about 10% of i9
single-thread decode time, that projects 2.2-2.5% at one worker, the size the i9 rule asks
about.

An end-to-end VM pairing (16 rounds, Wikidata, 1 thread pinned) agreed byte for byte but
was too noisy to read (paired ratios 0.75 to 1.50, equal minimum walls): the i9 decides.

## In-place timing on the VM ([insitu-vm.txt](insitu-vm.txt))

After the i9 verdict: the elimination timed inside the real 1T decode (`ab child mibz2 1`,
`Instant` around the call, both builds instrumented alike, 12 interleaved pairs, one pinned
vCPU). Every one of the 233 Open blocks goes through `eliminate_plain`. Base 42.0 ms, port
30.5 ms (paired median 0.775, range 0.60-0.91), 11.5% of base wall; the whole-decode pairs were
too noisy (rest-of-decode ratio 0.79-1.13) to show where the saved time went. Columns: round,
arm (b base, c port), elimination ns, wall s.
