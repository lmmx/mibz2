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
