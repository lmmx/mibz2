# The i9-confirmed A6b endpoint, ported into shipped `OpenCells`

*6 December 2026, claim [`a6b-overlay-dict-route-scoped-rescue`](../../../frontier/claims/a6b-overlay-dict-route-scoped-rescue.toml).
Local evidence only (a 4-vCPU Xeon VM): instruction and simulated-cache counts, exactness and
tests. Nothing here is a wall-time verdict; the claim's frozen stop test decides on the i9.*

## What was ported

[`decoder-composition--a6b-aos6fp-ship-i9`](../../../research/composition-probes/a6b-aos6fp-ship-i9/README.md)
measured #2484's `Aos6FastPerCh` endpoint inside shipped scheduling on the i9 and named its next
step: port it into root `src/open` under this claim. As a kernel it was 4.1-4.2% faster than
shipped `OpenCells` at one lazy worker, about a third of that from the probe's reimplementation of
the adapter and the rest (2.2-2.8%) from the endpoint itself; under shipped scheduling at 10 and 20
threads the pre-registered LPAIR form read 0.981-0.982 with no RSS or text cost.

The port changes only `src/open/endpoint.rs` (and two doc lines in `src/open.rs`):

1. **One node layout.** Every block's nodes are six words (`prev`/`next` per side, width, word),
   the layout shipped already used past 21,844 strips (`Wide`); the four-word packed `Narrow`
   links, with their shifts and masks, are gone. On Wikidata the arena still fits below the `m`
   words `edges` takes anyway (`mux::order_in_edges_costs_nothing_on_full_blocks` holds).
2. **Nodes named by offset.** A node's name is the index of its first word, so a link is the
   offset itself: a node access is one add and one bounds check, with no multiply. (The probe
   reached the same cost with `[[u32; 6]]` rows, `as_chunks_mut`, which needs Rust 1.88; the crate's
   `rust-version` is 1.80.)
3. **The elimination step** (`eliminate`, `#[inline(never)]`) keeps the two tails, their widths
   and words in registers, replaces `y` by `x` in place on equal widths, and re-reads only the node
   a step moved.
4. **The dictionary.** The 24 KiB `pairs` + `contents` cache, zeroed for every block, is replaced
   by a 1 KiB per-byte table on the stack (a slot counts only for the byte that wrote it, so each
   new byte starts from an empty table with nothing cleared; a short word compares as one `u128`)
   and the LPAIR form's 512 B pair cache for long words keyed by (rule, byte).
5. **Counts only where read.** `Counts::steps` is counted in test builds; the bands' word counts
   (`words` .. `longest`) in test builds and under the `census` feature. Production never read them.

No `unsafe`. Output, errors and the `Counts` the tests compare are unchanged.

## Local evidence

- **Exactness.** All 311 library and integration tests; the `open::` tests also under
  `--features a6b-endpoint-redesign` and `--features census`; `clippy --all-targets --all-features
  -D warnings`. `ab` at 1 and 4 threads, `mibz2` and `mibz2-workers-lazy`, base and candidate on
  the seven bench corpora (`ab gen` scale 2 and Wikidata): 56 runs, one output hash per corpus.
  `examples/fuzz.rs`: 19,888 mutated cases in 120 s (seed 11), 0 failures; 240 s (seed 7) clean.
- **Instructions and simulated cache, one lazy worker, Wikidata** ([`callgrind.txt`](callgrind.txt);
  `--LL=2097152,16,64`, a 2 MiB last level as on the probe's report):

  | | base `12177e9b` | candidate | ratio |
  |---|--:|--:|--:|
  | instructions, whole decode | 4,215.1 M | 4,076.0 M | 0.967 |
  | endpoint (`induced`, inclusive) | 668.1 M | 529.0 M | 0.792 |
  | endpoint data reads | 123.8 M | 87.6 M | 0.707 |
  | endpoint data writes | 85.2 M | 68.7 M | 0.806 |
  | L1 read misses, whole decode | 57.81 M | 56.82 M | 0.983 |
  | L1 write misses, whole decode | 16.06 M | 18.28 M | 1.138 |
  | last-level misses, whole decode | 11.92 M | 11.90 M | 0.998 |

  The L1 write misses come from writing six words a node instead of four as the nodes are made. The
  probe's engine shows the same rise against its own copy of `Narrow` (16.37 M to 18.58 M), and it
  transferred on the i9 regardless.
- **Against the probe's engine**, in one executable (`research/composition-probes/a6b-aos6fp-ship-i9`'s
  child built at this head, whose `ship-open` arm is this port): the probe's `opt-aos6fp-lpair` endpoint
  is 516 M instructions inclusive against its `opt-narrow` copy's 680 M; this port's is 529 M against
  shipped's 668 M. The port keeps about 92% of the probe engine's endpoint saving. The probe's
  separate adapter saving (`opt-narrow` 0.6% fewer instructions than shipped) is not in this port.
- **Wall time** on this VM: 30 rounds pinned at one worker read 1.000 [0.958, 1.043]; the VM's
  noise is wider than the effect, so it decides nothing.

- **CI's open-route diagnostic** (PR #2592 at `97225f0e`, the bench workflow's paired head-against-base
  cell, `mibz2-workers-lazy` at one thread, 10 rounds, outside PERFORMANCE-POLICY's acceptance rule):
  Wikidata wall 0.976 [0.968, 0.984], CPU 0.976 [0.968, 0.984], peak RSS 26 MB both; text
  1.000 [0.991, 1.010]; same bytes. The calibrated transfer ledger puts this cell's ratio at about
  1.0x of the i9's (0.92-1.10x).

## Expected effect and next step

At one lazy worker, the probe's matched endpoint effect was 2.2-2.8% of wall for 3.9% fewer
instructions; this port saves 3.3%. The claim's frozen bars (from #1795) are 0.970 at
`mibz2-workers-lazy/wikidata/1`, 0.980 at `mibz2/wikidata/6` and 0.975 CPU at `mibz2/wikidata/8`,
so the physical run is a genuine test, not a formality: CI's 0.976 at the one-worker cell, if it
transfers at about 1.0x, misses the 0.970 point bar while passing its 0.990 interval bar. The registration the stop test prescribes
is [registration.md](registration.md) (harness `bench/a6b_aos6_perch_i9.py`); it needs the claim
admitted and one independent C6 review before it is queued.
