# Code-keyed RLE1/CRC summaries: a census of reused work

Investigation `decoder-composition--code-keyed-rle1-crc-census` (mechanism
`code-keyed-rle1-crc-summary`), lead "Build for the queries the decoder actually asks", second
instance (frontier/claims/decoder-composition.toml, owner 22:58 and 23:02, 6 December 2026).

## Frozen protocol (written before any held-out data was read)

### Question

OpenCells names a dictionary code for every retained-row visit before RLE1 and CRC see a byte.
If each frequently used code carried its exact RLE1 expansion and CRC effect (the summary
algebra of #2318: `R(uv) = R(u)·x^(8|v|) + R(v)` and the RLE1 transducer summary), computed once
per block, and the emitter reused it on every visit, how much inline RLE1 and CRC work would
that replace, net of building the summaries, applying them, and the extra bytes the hot loop
reads? Count reused work, not reused codes. Is there a small set of codes whose spellings are
long enough and frequent enough to pay?

### Prior attempts (prior-attempt rule)

- `docs/journal/monodromy/2026-11-10-rauzy-veech/rle1_crc_on_grammar.py.txt` (#2318's algebra):
  proves the summaries compose exactly and that RLE1's entry state is not forgotten at the first
  byte change (one bit survives, carried by run lengths mod 5). It priced nothing.
- `single-pass-rle1-crc` (frontier/dead-ends.tsv): bulk PCLMUL CRC 61.8 ms and AVX2 RLE1 scan
  42.0 ms over the corpus (VM, 1W, L1d-hot), 72.3% of A9; one-pass in-place variants STOP.
  This census does not revisit fusing the bulk passes; it asks whether per-code reuse removes
  bulk work, which no earlier record counted.
- `rle1-inplace-shift`, `iterated-open-contraction` (decoder-composition STOPs): different
  mechanisms (placement and dictionary iteration), noted, not re-tested.
- What has changed: the 22:58 lead keys reuse by the dictionary code that the walk already
  names. No record counts per-code reuse of RLE1/CRC work.

### Data and split

`corpora/wikidata.bz2` (SHA-256 `82f65ace…c2c29915`, built by bench/corpus.sh), its 233
Open-admitted blocks in stream order (`n >= 1024`, `1/64 <= r/n < 0.21`, the loader of
research/synthesis/open-residual-run-floor): the first 117 are **train**, the last 116
**held-out** (the same split as that census and #2599). Thresholds are fitted on train only;
held-out is read once, after the fitted rule is committed.

### Exact objects (standalone `#![forbid(unsafe_code)]` checker, `checker/`)

Per block: `L`, `LF`, maximal L-runs; retained rows are rows of runs of width `<= 16` plus the
marked row when it falls in a thick run (`open::split` at `LIMIT = 16`). For each retained row
`s` the walk from `LF(s)` through non-retained rows until it meets a retained row spells the
word `w(s)` (forward text order, ending with `L[s]`), length `ℓ = height + 1`. A **band** is a
maximal set of retained rows of one byte whose `LF` images are consecutive and whose walks stay
adjacent row-by-row and end at the same step; its rows share one word and one code. Band
**width** `f` is the code's reuse count in one decode.

Validation, all required before any number is read:
- V1: per block, the concatenated words in text order equal the inverse BWT; RLE1-decoding them
  and taking CRC-32/BZIP2 gives the block's stored CRC (233/233).
- V2: retained count `m`, longest word and word-band count agree with the shipped kernel's own
  `census` records (`examples/census.rs`); band counts are reported against the kernel's
  `bands`. If my bands are coarser than the kernel's, code-keyed reuse here is an upper bound
  on the kernel's, and the report says so.
- V3: the RLE1 transducer and the summary combine are checked against a bytewise reference on
  every visit of every block (output bytes and exit state; CRC remainder).

### What a summary replaces, and what it costs (frozen cost model)

A summary for code `b` holds the RLE1 output of `w_b` from the FRESH state, its exit state and
`R(output)`. It applies to visit `v` only when transducing `w_b` from the visit's actual entry
state gives the same output and exit state as from FRESH (otherwise that visit falls back to
inline work). For an applicable visit with expanded length `e_v`:

- inline work replaced: `c_r·ℓ + c_c·e_v`, with `c_r = 42.0 ms / P` (P = the corpus's pre-RLE1
  bytes) and `c_c = 61.8 ms / 209,700,196` (the receipt above, same machine class);
- per use: one CRC combine and state check `c_u`, plus `s = 8` summary bytes read at
  `c_x = 0.1 ns/B`;
- per selected code, once per decode: `c_b·ℓ + 10 ns`, `c_b = 2.0 ns/B` (bytewise CRC and
  transducer over the word);
- per maximal stretch of non-summarised visits between summarised ones (text order): one extra
  combine `c_u` (the bulk pass's piece joins the chain).

Scenarios: optimistic `c_u = 1.0 ns` (four independent lane chains, throughput-bound, `c_x = 0`),
**central `c_u = 3.0 ns`**, pessimistic `c_u = 8.7 ns` (one serial clmul+Barrett chain, ~20
cycles at 2.3 GHz). `W_bulk` = inline RLE1+CRC work over every visit of the split.

### Selection rule (fitted on train)

Per block, at construction time, select band `b` iff `f_b >= F*` and `ℓ_b >= L*`. Grid
`F* ∈ {2,3,4,6,8,12,16,24,32,64}`, `L* ∈ {2,3,4,6,8,12,16,24,32}`; choose the pair maximising
central net saving summed over train. Also reported, not judged: the per-code positive-part
oracle (each code selected iff its own central net is positive, gap costs ignored) on both
splits, and a spelling-keyed upper bound (bands with equal words merged per block).

### Frozen decision rule (held-out, train-fitted rule, central scenario)

- **PAYS:** net saving `>= 10%` of held-out `W_bulk`, selected codes `<= 25%` of word codes,
  and net saving still `> 0` in the pessimistic scenario.
- **MARGINAL:** net saving `> 0` but below PAYS.
- **NO_PAY:** net saving `<= 0`.

Next action by verdict: PAYS → a separate paid investigation (per-lane CRC chains with summaries
applied under an M2-style assembly), registered as a frozen workstation recipe before timing;
MARGINAL → recorded with the code-length distribution, no build; NO_PAY → scoped STOP in
frontier/dead-ends.tsv.

Scope limits stated now: this prices work, not an assembly. The shipped decoder runs RLE1 and
CRC as bulk slab passes, so a summary removes work only under an assembly that applies it per
visit in output order. The census says whether that assembly would have work to remove.

### Budget

3 active hours; local CPU only; zero decoder timing; zero queue entries; no `src/` or `bench/`
edits.

## Arm P1, frozen before its data (23:15Z): pay the CRC half on this machine

The census verdict (below) rests on the cost model, and its largest term is CRC (`c_c` 0.295
ns/B against `c_r` 0.200). P1 executes the CRC half for real, on the 116 held-out blocks'
decoded bytes, single-threaded on this VM, to check the model before any decoder build.

- **Control `B`:** `mibz2::crc::crc32(block_output, Kernels::detect())` (the shipped PCLMUL fold).
- **Arm `S`:** a CRC register walked over the visits in text order. A visit of a code the
  fitted rule selects (`F* = 6`, `L* = 12`), when applicable, is one combine
  `s = s·x^(8e) mod P ⊕ R(w_out)` (PCLMUL multiply and Barrett reduction, research-only
  `unsafe` behind runtime detection, checked against the bitwise reference on 10^6 random
  pairs at start). Every other visit's bytes are folded into the same register with
  `mibz2::crc::update_with` over the maximal contiguous stretch. Inside the timed region, per
  block: each selected code's `R(w_out)` (by `update_with`) and `x^(8e) mod P` (square and
  multiply from a fixed table of `x^(2^k)`) are built once. Outside it: the visit list, its
  applicability flags and the selected codes' expanded words (an M2-style assembly would hold
  these; P1 does not price that assembly).
- **Exactness:** both arms equal the stored block CRC on 116/116 blocks, every round.
- **Protocol:** 7 rounds, arms alternated per block (`B S` then `S B`), median of per-round
  totals; VOID if either arm's per-round totals have a coefficient of variation above 10%.
- **Decision:** `S/B <= 0.80` PASS (the CRC half saves at least 20% in real execution, and the
  census's central CRC prediction is compared with it); `0.80 < S/B < 1.00` WEAK; `S/B >= 1.00`
  FAIL (the combine costs more than the fold it replaces; the census verdict is then not
  actionable for CRC and says so).
- Budget: 45 minutes. This is local exploratory timing of one stage, not a decoder result and
  not production qualification.
