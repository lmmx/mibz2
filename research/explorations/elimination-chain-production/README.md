# elimination-chain-production: the register-chain Narrow elimination in `src/`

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
| `miri_narrow_sound_refuses_an_arena_outside_i` | a link half naming no node (either half, either side) or a word past `limit`: the check refuses |
| `miri_construction_keeps_invariant_i` | over an arena of `u32::MAX`, `node` zeroes links; `node`, `append_to`, `close` refuse a bad id or word |

RESULTS_PLACEHOLDER
