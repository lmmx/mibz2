# A CRC-carrying excursion monoid for RLE1

- **Investigation:** `grothendieckian-synthesis--crc-excursion-monoid`
- **Mechanism:** `crc-two-register-normal-form`
- **Base:** `origin/master` `92fc689e338674120f6191a8c56cfba2132f222e`
- **Draws on:** [cut-cocycle-decoder](../cut-cocycle-decoder/README.md) (#2774) and
  [rle1-crc-transfer-summary](../../composition-probes/rle1-crc-transfer-summary/README.md)

---

## Frozen protocol (written before the checker ran)

### 1. Question

[Routing and spelling](../../../docs/journal/2026-12-08-routing-and-spelling/README.md) accepted a
caveat on #2774: its two-counter normal form `(b, m mod 5, A, B; N, D)` carries the exit state
and length of a piece entered in an unknown RLE1 state, but not the CRC of what the piece emits
before its tracks merge. The [forward fibre evaluator](../../../docs/journal/2026-12-08-forward-fibre-evaluation/README.md)
counts "RLE1 summary, decoded length and CRC contribution" at about 71,000 constant-time
compositions per held-out block, which needs exactly such an object. The earlier
[CRC transfer](../../composition-probes/rle1-crc-transfer-summary/README.md) carries the CRC by
the naive lift (five cases, five lengths, five remainders, logarithmic zero shifts).

Questions:

1. Is there an exact composable summary that carries, for **every** entering state, the exit
   state, the emitted length and the CRC register action of the emitted bytes, composing in
   constant work (a bounded number of GF(2)[x] products modulo the bzip2 polynomial)?
2. How much CRC data must it carry beyond #2774's tag and two counters? In particular: does a
   head run need any register, and do the two tracks need one register each?
3. What does it cost per composition and per block at the forward evaluator's granularity,
   against folding the CRC over the emitted bytes?

### 2. Material

- `research/synthesis/cut-cocycle-decoder/cutglue.py` (imported unmodified): the transcription
  of `src/rle.rs` `unrle_scalar`, the eager automaton, the normal form and the table CRC.
- `research/composition-probes/rle1-crc-transfer-summary/README.md`: the CRC action
  `(n, r)` and the pending-byte substitution.
- `src/crc.rs`: polynomial `0x04C11DB7`, non-reflected, initial register `0xFFFFFFFF`,
  final complement.

### 3. Form of result sought

(a) and (d) of the programme: a monoid `M_crc` with a homomorphism from pre-RLE1 words that
factors the full CRC-carrying behaviour, a statement of how many registers it needs and why,
and a paper price. Mathematics first; no timing, no decoder change.

### 4. Checks that will establish it

`check.py` (standard library only) writes `report.txt` and must reproduce it byte for byte.

1. **CRC algebra.** The register update is affine, `R -> R x^(8n) + C0(s)`; a run of byte `b`
   has `C0(b^n) = b K (x^(8n) + 1)` with `K = x^32 / (x^8 + 1) mod P` (which needs `x^8 + 1`
   invertible modulo P); checked against the table CRC for every byte and `n <= 300`, and the
   check vector `123456789 -> 0xFC891918`.
2. **Normal form.** For every nonempty word over `q = 2` to length 12 and `q = 3` to length 8
   (letters taken from bytes that include 0, 1, 4 and 255, so count bytes zero and large occur),
   and seeded byte words, the CRC-carrying normal form evaluated at **every** one of the 1,025
   entering states (exhaustive range: the five representatives and a seeded sample of pending
   bytes; seeded words: all 1,025) gives the exit state, length and zero-seeded CRC of the
   bytes the eager automaton emits.
3. **Composition.** A composition rule using the two forms only, in constant work, gives the
   normal form of the concatenation (exact equality of representations) on all splits in the
   exhaustive range, and is associative on seeded triples.
4. **Block CRC with no byte emitted.** For every cut set of every text over `q = 2` to length 10
   and `q = 3` to length 7, and seeded byte cut sets, folding the pieces' normal forms (left
   fold and balanced tree) and evaluating at the idle state gives the serial output length, the
   `RunUnfinished` verdict and the bzip2 block CRC, without writing any byte.
5. **Register count.** (i) Single runs: the CRC of each case is a function of its length (zero
   registers). (ii) Two registers are needed: over a family with one tag and fixed `(N, D)`,
   the GF(2) affine span of the register pair has dimension 64; and explicit witnesses are
   exhibited (by a birthday search) of pairs of words with equal tag, `N`, `D` and track-A
   register but different track-B register, and vice versa.

### 5. Budget

One working session (about three hours), checker under ten CPU minutes, no timing, no
workstation run, no decoder change. A failed check is preserved in the record before any fix.

---

## Investigation log

- The reference [crcmonoid.py](crcmonoid.py) was written after the freeze and smoke-tested on
  3,000 seeded words before the checker ran. It imports `cutglue.py` unmodified.
- **First complete run: checks 1 to 4 passed; check 5 (i) failed.** Its assertion compared every
  single-run case with `b K (x^(8L) + 1)`, but `cg.reps(b)` gives case 4 the pending byte
  `b + 1`, whose CRC carries the pending-byte term that the statement itself sets aside. That is
  a slip in the checker, not in the construction: `evaluate` already applied the term and
  check 2 had confirmed it on every entering state. The assertion now adds the term for case 4,
  and the report line says so. Nothing else changed, and the first run's lines for checks 1 to 4
  are identical to the committed report.
- `python3 check.py > report.txt` reproduces [report.txt](report.txt) byte for byte (about six
  CPU minutes, standard library only). Check 1 also confirms the fast zlib-based remainder used
  for long outputs against the table CRC.

## Results

Notation as in [cut-cocycle-decoder](../cut-cocycle-decoder/README.md): a piece `w` with first
byte `b`, head run `b^m`, break byte `d`, tracks A (from `(d, 1)`) and B (from `I`), case
`i* = (4 - m) mod 5` on track B. `P = x^32 + 0x04C11DB7`; `C0(s)` is the zero-seeded remainder,
so the register runs `R -> R x^(8|s|) + C0(s)`.

### 1. A run's CRC is a function of its length (proved; check 1)

`C0(b^n) = b x^32 (1 + x^8 + ... + x^(8(n-1))) = b K (x^(8n) + 1)` with
`K = x^32 / (x^8 + 1) mod P = 0xBA2C591F`. The division is legitimate because `x^8 + 1 = (x + 1)^8`
and `P(1) = 1` (fifteen terms), so `x + 1` does not divide `P`. Consequently, for any word `Z`,

    C0(b^k Z) + b K x^(8 (k + |Z|))  =  C0(Z) + b K x^(8 |Z|),

independent of `k`. Call the right side the **normalised remainder of `Z` behind `b`**. A head
run therefore costs no register: once the shift `x^(8L)` of the length is known, which any
CRC-carrying summary must hold to compose, the run's remainder follows.

### 2. The CRC-carrying normal form (derived; checks 2 and 3)

    ('run', b, m; s)                                s = x^(8n),  n = m + (b - 1) floor(m / 5)
    ('brk', b, m mod 5, A, B; N, D; sA, sB; CA, CB)  sA = x^(8N), sB = x^(8(N + D))

The tag and integers are exactly #2774's. The two registers are the tracks' normalised
remainders: `CA` behind `b` of `d . A(v)`, and `CB` behind `b` of `b^d . B(v)` (case `i*` reads
`d` as a count of `b`). Each entering case then emits

    C0_i = b K x^(8 L_i) + (CB if i = i* else CA)  [+ (c xor b) K (1 + x^(-8b)) x^(8 L_4) for a pending (c, 4)],

with `x^(8 L_i)` equal to `sA` or `sB`, times `x^(8(b-1))` when `eps_i != 0`. The last term is the
[pending-byte substitution](../../composition-probes/rle1-crc-transfer-summary/README.md) in closed
form: case 4's first `b` output bytes are copies of the pending `c` instead of `b`, and `c`
enters linearly. A single run has the same formula with `CA = CB = b K`.

**Composition** (`compose`, constant work, no exponentiation, the two forms only):

- run `b^m` then a form starting with `b`: add the head, `m` and the shifts, with the
  carry `x^(8(b-1))` when `m mod 5` and the right side's head phase pass 5; registers unchanged
  (section 1);
- run `b^m` then a form starting with `d != b`: the break. Evaluate the right form at `I` (case
  0) and at `(b, 4)` (case 4 with pending `b`): track A is the first, track B the second, and
  `C_track = b K sh + C0`;
- a break form then anything: evaluate the right form at `A` and at `B` (whose pending bytes,
  if any, are known), and update each track as `N += l`, `s *= sh`, `C <- C sh + C0`.

Each evaluation is one or two products modulo `P` (plus two for a pending correction), and each
track update two. A composition is 6 to 8 products in all. Check 2 compares evaluation with the
eager automaton's bytes on 411,480 (word, state) pairs, including all 1,025 entering states on
seeded byte words. Check 3 finds `compose` equal to the direct normal form on all 291,792 splits
in the exhaustive ranges, and associative on 20,000 seeded triples. So `M_crc` is a monoid with a
homomorphism from words, and forgetting `(sA, sB, CA, CB)` gives #2774's `M`.

### 3. Exactly two registers (proved; check 5)

*Sufficient:* section 2. *Necessary:* an exact summary determines every case's remainder and
length, hence `CA = C0_i + b K x^(8 L_i)` from any `i != i*` and `CB` from `i*`. So any exact
summary determines the pair `(CA, CB)`, and the pair is all the CRC information it needs beyond
#2774's form (the shifts are functions of `N` and `D`). Check 5 shows the pair does not collapse:

- the family `b d^4 e_1^4 ... e_16^4`, in which the tracks never merge and alternate as count
  readers, keeps the tag `(2, 1, (7,4), (7,3))` and `(N, D) = (1085, 2)` fixed over 400,000
  distinct words. The GF(2) affine span of `(CA, CB)` over them has dimension **64**;
- a birthday search found explicit pairs of words with equal tag, `N`, `D` and `CA` but
  different `CB`, and pairs with equal `CB` but different `CA`. Neither register is a function of
  the rest of the summary (the words are in [report.txt](report.txt), confirmed through the
  automaton and the table CRC).

So the minimal exact CRC-carrying summary is #2774's tag and two counters **plus two 32-bit
registers**, and a single run needs none. When the tracks merge (text without runs merges three
bytes in), `CA + CB` is determined by the bytes before the merge point and the shifts. That is
a bounded-data refinement for synchronising pieces, but the general form needs both registers,
because a piece may stay unsynchronised for its whole length.

### 4. The block CRC with no byte written (checked; check 4)

Folding the pieces' forms (left to right, or as a balanced tree, which is the parallel prefix)
and evaluating at `I` gives the block's output length, its `RunUnfinished` verdict and its bzip2
CRC: `CRC = (0xFFFFFFFF x^(8L) + C0) xor 0xFFFFFFFF`. On `RunUnfinished` the decoder's partial
output drops the final `c c c c`, and the partial register is recovered as
`(R + C0(c^4)) x^(-32)`. This holds on all 867,011 cut sets of the exhaustive texts and 20,000
seeded byte cut sets, including RLE1-encoded and truncated ones, with 49,840 ending in
`RunUnfinished`. No piece's head is written. That is the difference from #2774's glue, which
wrote each head once its entering state was known.

## Price (paper estimate; no timing)

Measured anchors: the shipped CRC fold costs **0.25 to 0.37 cycles a byte**
([CHANGELOG](../../../CHANGELOG.md) 0.26 -> 0.25 c/B; the AVX2 ring's isolated 0.29 c/B; the
2026-10-27 compute frontier's 0.37 c/B). The held-out forward evaluation has 8,244,961
sub-pieces for 104.4 MB, about **71,000 compositions** and **12.7 output bytes per composition**
per block ([forward fibre](../../../docs/journal/2026-12-08-forward-fibre-evaluation/README.md)).

Estimates, not measurements: a 32-bit product modulo `P` by PCLMULQDQ and Barrett reduction is
three carry-less multiplies. On the i9's Skylake-family core (latency about 6 cycles, one a cycle)
that is about 20 cycles of latency, with about one product of loop-carried latency in a fold.
6 to 8 products and the tag logic put a composition at **about 30 to 50 cycles**.

| granularity | compositions a block | CRC by the monoid | CRC by folding the 0.90 MB output |
|---|---:|---:|---:|
| forward-fibre sub-pieces | ~71,000 | 2.1 to 3.6 Mcycles | 0.23 to 0.33 Mcycles |
| Open edges (7.7 B) | ~117,000 | 3.5 to 5.9 Mcycles | same |
| lanes or 64 KiB tiles | 4 to 16 | ~0.001 Mcycles | same |

- **Break-even** is about 30-50 cycles over 0.25-0.37 c/B, so **80 to 200 output bytes a
  composition**. At sub-piece granularity (12.7 B) the monoid costs **6 to 16 times** the fold it
  would replace, and any decoder that emits the bytes can fold their CRC as it writes them.
- **Against the naive lift** ([rle1-crc-transfer-summary](../../composition-probes/rle1-crc-transfer-summary/README.md)):
  that summary stores 72 logical bytes (five states, five u64 lengths, five remainders) and
  composes by ten applications and five joins with logarithmic zero shifts. `M_crc` stores about
  29 (tag about 5 bytes, two i32, four u32) and composes in 6 to 8 products. The cached shifts
  can be exchanged for a two-level table lookup of `x^(8L)` (two 1,024-entry tables cover
  `L < 2^20`) at one more product per evaluation.

**Reading.** The caveat is closed as mathematics: the CRC rides the forward evaluator's
compositions exactly, at two registers and constant work. It is not a cheap rider, though. For
the forward evaluator the economical split is to carry #2774's integer form per sub-piece, for
offsets and entering states, and to fold the CRC over bytes as they are emitted, gluing tiles by
one shift each ([cut-cocycle](../cut-cocycle-decoder/README.md), section 5). `M_crc` pays where a
CRC is wanted at granularity coarser than about 200 bytes a composition, or before any byte
exists: verifying a block (or rejecting it, `BlockCrc`) from summaries ahead of emission, or
verifying the expansion of a reused grammar node once, and not per occurrence. Each of those
needs a producer that already holds the summaries, so no probe is opened here.

## What this changes in the programme's picture

- The routing-and-spelling caveat is answered: a full CRC-carrying monoid exists, it is #2774's
  `M` extended by two registers (exactly two, by section 3), and it composes in constant work.
- The forward evaluator's sentence "RLE1 summary, decoded length and CRC contribution at about
  71,000 constant-time compositions per block" stands exactly, but the CRC part of it is priced
  at 6 to 16 times the fold over emitted bytes. The CRC should ride the bytes, not the
  summaries, unless a composition covers more than about 200 output bytes.
- **Library handoff**, with #2774's sections 1 to 3, for a future `spin-arb/automata-theory`:
  a sequential transducer's interval summaries with a linear (CRC) output weight factor through
  `finite tag x Z^r x V^s`, here with `r = 2` and `s = 2` (`V = GF(2)[x]/P`). The run lemma (a
  geometric sum's weight is affine in its shift) is what keeps `s` equal to the number of tracks,
  not the number of cases.
