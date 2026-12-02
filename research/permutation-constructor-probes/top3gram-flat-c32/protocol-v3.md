# v3 investigation: level-synchronous BWT-ordered backward trie

Claim: `permutation-constructor-golf`. Source baseline: `bf473dd` (master). Frozen before implementation or timing, 2 December 2026 03:00Z.

## Question and prior record

Can a level-synchronous (breadth-first) backward-LF trie, processed in increasing BWT order, cut the online constructor cost of the exact `top_3gram_flat_c32_1lane` product below the existing `v2_back_trie_mlp4` record? `v2` remains the matched comparator in the same binary. Its receipt (`frontier/atlas/constructors/2026-12-01-top3gram-flat-c32-online-baseline.md`) attributes 79–81% of `C` (593–621 ms on 116 held-out blocks) to `prop`. It suggests the multi-row DFS bookkeeping (`byte_head`/`byte_tail` linked lists, `child_nodes`, `seg_pool`, per-node scratch accounting) at about 160 ns per multi-row node, plus about 12.0 M singleton chase steps whose `runs` lookups are random L2/L3 accesses. That attribution is a hypothesis, not an isolated measurement.

## Distinct mechanism (`v3_level_bwt`)

Phase 1 (`discover`) and Phase 2 (`build_packed_runs`) are shared unchanged with `v1`/`v2`. Phase 3 replaces the depth-first trie:

1. **Level frontier in BWT order.** The live frontier at backward depth `d` is a list of pieces `(lo, hi, dst, node)`. Each piece is an affine `dst` segment of a trie node's contiguous BWT interval. The frontier is kept sorted by `lo`, so the `runs` cursor only moves forward within a level (bucket jump or linear advance). There is no per-piece bucket lookup from a random position, and access is monotone.
2. **Byte-radix children with no sort.** For a byte `c`, `LF_c` is order-preserving. Pieces generated while sweeping the sorted frontier are appended to 256 per-byte lists, which are already sorted within each byte. Reading the lists in byte order gives the next sorted frontier. Two double-buffered sets of 256 lists and a 256-bit occupancy mask replace `byte_head`/`byte_tail`/`child_nodes`/`seg_pool` and their per-node clearing.
3. **Node identity by adjacency.** All pieces of one node are adjacent in the sorted frontier. A child node `(parent, c)` therefore takes its id from per-byte `last_parent[c]`/`last_child[c]`, which needs no reset because node ids are globally unique.
4. **Words by parent pointers.** Each minted node records `(parent, byte)`. A leaf is detected by the same dichotomy (the first piece inside `[l3, r3)`) and mints its spelling by walking parent pointers. That walk yields forward order directly, with no `word_stack` and no per-singleton suffix copy into a suffix arena. Width-1 nodes take the same path as wide nodes: there is no separate singleton chase or MLP queue.
5. The `orig_ptr` handling is unchanged: it is a separate width-1 root when outside `[l3, r3)` and is point-split when a child covers it. Wide-code (`extra`) handling is also unchanged.

Charged costs: all phases, as in `v2` (`discover`, `table`, `prop`, `pad`), plus the actual 1-lane `consume_flat_c32_1lane` consumer. Peak scratch charges `runs`, `bucket_run`, and the **capacities** (not lengths) of the node arrays and both frontier list sets, sampled at every level. This is conservative relative to `v2`'s length-based estimator, and the difference is stated. Persistent representation bytes must equal `v2`'s product size (word codes may be minted in a different order; the comparison is per anchor `(next_anchor, word bytes)`).

## Exactness (Rule 0, before any timing)

`v3` is added to the existing `exact` verification. Every check that compares `v1`/`v2` against `v0` also compares `v3` per anchor `(next_anchor, word bytes)`, with an equal `m`/`mark` and byte-identical decoded output against `mibz2::bwt::walk`. This covers exhaustive `n = 1..=6` generic permutations with every `orig_ptr`, invalid-input rejection, the synthetic/self-overlapping/multicycle suite, the guard corpora and all 431 Wikidata blocks (233 admitted plus 198 forced). A single mismatch is a STOP.

## Comparison, budget and decision

- **Machine:** this cloud VM (`Intel Xeon Processor @ 2.10GHz`, 4 vCPU, shared). This is a new local cell: no comparison with the 2.30 GHz Haswell receipt values, which stay historical. Single thread pinned with `taskset -c 2`. Builds: baseline x86-64 and `-C target-cpu=native`, with the pinned toolchain available here (recorded in `environment.txt`). No parallel build jobs during timing.
- **Arms (new subcommand `bench3`, so the original `bench` command is unchanged):** `ctrl_open_fwd_4lane`, `v2_back_trie_mlp4`, `v3_level_bwt`, rotated and interleaved.
- **Development screen:** the first 117 admitted canonical blocks, WARM, 3 repeats, one invocation per build. **Continue to held-out only if the median `prop` and `C` of `v3` are ≤ 0.90× `v2` in at least one build.** Otherwise record a scoped STOP with the phase evidence.
- **Held-out:** the last 116 admitted blocks, 7 rotating interleaved repeats, WARM and EVICT64, one invocation per build. Guards: 5 WARM repeats, one invocation per build. Canonical corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. Binaries are frozen (SHA-256 recorded) before the held-out run, with no tuning afterwards.
- **Validity:** an invocation is VALID iff the `ctrl_open_fwd_4lane` `C+E` spread `max/min ≤ 1.25` in each regime. VOID runs are retained verbatim and may be repeated once, unchanged, at most.
- **Rule A (constructor record):** `v3` establishes a new online constructor record for this product on this cell iff the median `C` ratio `v3/v2 ≤ 0.85` **and** `max(C_v3) < min(C_v2)` (zero repeat overlap) in 4/4 held-out cells (2 builds × WARM/EVICT64). It is reported as a weaker supported improvement if the ratio is ≤ 0.95 with zero overlap in 4/4, and otherwise as no established gain. Peak scratch is a stated price: a rise above 2× `v2` is reported as a cost against the record, not hidden.
- **Rule B (paid break-even, informational):** the `C+E` of `v3` against `ctrl_open_fwd_4lane` per held-out cell, where ≤ 0.95 in 4/4 is a paid VM break-even witness. This is not a decoder-adoption claim.
- **Rule C (guards):** report `guard_runs`/`guard_random`/`guard_text` with the same fallback rules as the v0–v2 protocol. Phase 1 is unchanged, so known guard failures are expected to persist and are recorded, not repaired here.
- **Budget:** at most 3 active hours after this registration, including implementation, exactness, the screen and held-out. Existing local resources only: no workstation queue, spending, root `src/`/`Cargo.toml`/`catalog.json` edits or decoder default changes. All code stays under the crate's `forbid(unsafe_code)`.
- **Conservation:** all raw outputs and per-repeat TSVs go to `data/v3/` with a SHA-256 manifest. The v0–v2 receipts and verdicts stay unchanged. There is no unchanged rerun to flip a verdict. A failed development screen stops this candidate, not the recurring claim.
