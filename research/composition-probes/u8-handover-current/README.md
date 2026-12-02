# u8-handover-current: the u8 symbol handover on today's decoder

*Investigation `decoder-composition--u8-handover-current`, 2 December 2026. VM-only exploratory
evidence, not production qualification. Registration frozen before data:
[registration.md](registration.md) (commit `bdaf2ef1`).*

## Question

The idea claim `u8-syms-handover-build` proposes handing the workers one byte per symbol
(`SymBuf`: bytes plus the sparse positions of symbol 256) instead of `Vec<u16>`. Its 28 November
dissection predicted cuts on both sides of the handover: about 7.5% of the scanner's A3 and about
half of `runs::front_avx2`'s first pass. Since then #1343 changed the scanner, which now stages
bytes and widens them to `u16` only at each flush. Does the handover still cut paid CPU on the
current decoder?

## Candidate

Branch `research/u8-handover-current`, commit `10dcddaa` (a merge of preserved prototype
`ffac2b97` onto master `1b978566`; master `f9113c95`, the base arm, has identical `src/`,
`examples/` and Cargo files):
- **Scanner:** #1343's byte-staged decoder is kept unchanged. `Patches::flush` becomes generic
  over a `SymSink`. `Vec<u16>` widens as before (public `block::Symbols`), and `SymBuf` appends
  the staged chunk as it is, recording symbol-256 positions behind a `255` placeholder. This
  replaces the prototype's duplicated scanner.
- **Workers:** the prototype's `CompactSymbols`, `runs::front_avx2_u8`, `mtf_avx2_compact` and
  plumbing are carried over unchanged. `runs.rs` and `mtf.rs` have not changed on master since
  the prototype's base.

## Exactness

- `cargo test --release`: all suites pass (225 lib tests, 0 failed).
- Byte parity with libbzip2 on all 7 corpora at 1 and 4 threads (14/14).
- 14/14 malformed inputs (5 bit-flipped `random`, a truncated `random`, a bit-flipped Wikidata
  header, each at 1 and 4 threads) give the base's exact error message, block and bit.

## Timed result (frozen rule): INCONCLUSIVE

Paired `ab run`, 15 rounds, order alternating, 4-vCPU VM. Ratio is candidate over base, as a
geometric mean with a 95% t-interval. Full tables are in `data/*.summary.txt`.

| build | Wikidata 1T CPU | Wikidata 4T CPU | Wikidata 4T RSS |
|---|---|---|---|
| default | 1.0453 [0.9888, 1.1050] | 0.9703 [0.9381, 1.0037] | 0.979 |
| JCC-32B | 1.0110 [0.9591, 1.0657] | 1.0019 [0.9547, 1.0514] | 0.955 |

PASS needed an upper bound of at most 0.98 in both builds, and no interval reaches it. STOP needed
every lower bound at or above 0.995, and none does. No guard's wall point estimate exceeds 1.02,
except `pattern` at 1T (1.056 [0.958, 1.164]) and `onebyte` at 4T (1.030 [0.971, 1.093]), both
of which are inside the noise. This VM's intervals are ±5–10%, too wide to resolve a lever of a
few per cent.

## Deterministic work (exploratory; not part of the frozen rule)

Callgrind instruction counts, one decode at one thread (`examples/bzcat 1`):

| corpus | base Ir | candidate Ir | ratio |
|---|---:|---:|---:|
| wikidata | 4,202,868,486 | 4,184,558,788 | **0.9956** |
| text | 438,355,114 | 432,985,171 | 0.9877 |
| random | 858,447,053 | 808,575,396 | 0.9419 |

- **The worker half removes no work.** `front_avx2_u8` executes 243.0 M instructions on
  Wikidata against `front_avx2`'s 240.2 M (+1.1%), and its intrinsic helper lines are
  identical. On text it is 46.6 M against 46.0 M. On random, `mtf_avx2_compact` runs 166.06 M
  against `mtf_avx2`'s 166.08 M. The front's instructions are per-run work, not the symbol loads
  and compares the u8 layout halves.
- **All of the saving is the scanner's widening.** It is the removal of the `u16` flush:
  −0.44% on Wikidata, and more where symbols are dense relative to output (random −5.8%).
- **Memory:** the halved symbol buffers lower peak RSS by 2–4.5% on Wikidata at 4 threads and
  by 7–8% on `random` and `records`. All of these are below the 10% primary memory-gain bar in
  `PERFORMANCE-POLICY.md` §2.

## Consequence

On the current decoder the u8 handover is a scanner-side and memory-side change of about 0.5%
of Wikidata work and a few per cent of RSS. It is not the cross-station CPU lever the claim
describes: the worker half's predicted −50% first pass does not appear as executed work. This
does not support spending the next admission slot on `u8-syms-handover-build` as a CPU lever.
A narrower scanner-only form (the `SymSink` flush, without the duplicated worker kernels) is the
part with measurable work removal. It could be priced on the i9 where `random`/`records` are
scanner-bound, but that is the claim holder's decision, not this investigation's.

Scope: 4-vCPU VM, no PMU, one machine. This is instruction work, not i9 time. Bandwidth or
L3 effects at 8 workers, which the claim also cites, are not measured here.

## Side observation: the worker's RLE1 shift memmove

While I was choosing this investigation, a temporary `eprintln!` in `rle::unrle_in_place` (master
`1b978566`, `examples/bzcat 4`, pinned Wikidata `82f65ace…`; output byte-identical to libbzip2)
logged every block on the parallel `decode_owned` route:
- 233 full blocks (median `n` = 900,000), and only 59 with a positive `shift`;
- the largest `shift` is 193 bytes;
- the `copy_within(first..n, first + shift)` that opens that room moves 49.9 MB, 23.8% of the
  209.7 MB output;
- every full block's buffer already has at least 56,240 bytes of capacity slack.

Emitting the walk's output at a small offset (for example 256 bytes, falling back to today's
move when `shift` exceeds it) would remove that pass. One pass over about a quarter of the
output is roughly 1% of worker CPU, which is estimated here and not timed. It is recorded for
a future claim and not pursued under this investigation.
