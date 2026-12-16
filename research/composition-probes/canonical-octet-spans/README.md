# Find a Huffman span before looking up any of its letters

**On the VM, the combined public reader took 48% less time than
0.5.30 at one thread on the 32 MB random fixture and 38% less at
four.** The new scanner accounts for another 15% and 19% off the
[fast LF reader](https://github.com/lmmx/mibz2/pull/3527) in the same
experiment. The change does not generalise to ordinary text or Wikidata.
Keep the text risk visible.

## The mechanism

Every Huffman lookup normally reads a length before the next address
is available. Many tables in the [random header sample](data/headers.txt)
have a nearly full set of seven-bit codes. The most used table in
block 1 has 127. Within a contiguous interval the next eight offsets
can be computed **without any table loads**. Test them in one word
while the CPU looks up the eight characters independently.

[plane.rs](plane.rs) accepts only a concrete interval [a,b) of at
least 96 single seven-bit codes. The builder must have minimum length
at least six, so there are no multi-symbol entries. All eight ten-bit
extensions of each accepted code must have exactly the same ordinary
entry. A special or malformed entry cannot slip through on a count
alone. The production builder resets the certificate on **every** build.
The reference builder exists only in tests and is not used to populate
production tables.

Let U mark the low bit of each of eight adjacent seven-bit lanes,
starting at bit 8 of the 64-bit reader. In each lane:

* Subtract aU. If the original high bit was clear and the resulting
  high bit is set, stop. For v below a, v − a − borrow is in [−33,−1],
  giving a set high bit after wrap.
* Add (128−b)U. If the high bit goes from set to clear, stop.
  For v at least b the result, including carry, lies in [128,160].
* Because a ≤ 32 and b ≥ 96, neither incoming carry nor borrow can
  hide an exception. It can flag v = a or v = b−1 early. On a
  conservative stop the ordinary decoder consumes the next code.

A refill guarantees 56 live bits including the reader's defined virtual
zeros at EOF. On a clear mask, [the loop](loop.rs.in) commits eight
bytes and skips exactly 56 bits. Otherwise the number of leading zero
bits divided by seven gives a safe prefix. Retire at most six, leaving
at least 14 bits for the ten-bit original step. Its slow path handles
EOB, long codes, symbol 256, invalid codes and bit position. Staging
has 20 writable bytes per batch and eight available symbol positions.
Speculative bytes after the committed prefix are outside every flush.
The normal tail handles the final group positions. No changed unsafe
operation, rewind, speculative second cursor or additional symbol pass.

## Measurements

[The first rule](PROTOCOL.md) passed on the first construction. The
[held-out compact scan](data/mask-hold.log) used .657 [.626,.689] of
stock process CPU on 32 random blocks after block four. Records .993,
text 1.006, first Wikidata stream 1.025. Whole serialized scanner output,
bit position and total symbols matched. This stage stops at the first
stream end and is separate from the full comparison below.

[The paid rule](PAID.md) was frozen at 68cf4a946 before taking the
four-arm comparison. Rust 1.99.1, default locked release profile,
Xeon Platinum 8573C VM, CPU 2 or CPUs 0–3. Each process decoded from
the compressed input through the public reader, checking both CRCs
and delivering the complete output. This includes every concatenated
member. Each of 32 full-output SHA-256 preflights matched the earlier
oracle and independent lbzip2. The 32 warmups and 768 measured runs
returned the expected hash and length. No exclusions. A cosmetic
progress string inherited from the eight-arm driver was corrected
afterward. The retained grid is four arms at every cell.

Medians in ms. Wall ratios are paired geometric means across 24 rounds
with 95% t intervals on log ratios. The final column isolates the scanner
by comparing the combined reader against the faster LF reader alone.

| Input | T | Stock | Both | Both / stock | Both / fast LF |
|---|---:|---:|---:|---|---|
| Random | 1 | 658.40 | 342.15 | .519 [.488,.551] | .846 [.796,.900] |
| Random | 4 | 253.40 | 156.30 | .619 [.562,.683] | .809 [.728,.898] |
| Records | 1 | 778.80 | 507.50 | .640 [.604,.679] | 1.051 [.984,1.122] |
| Records | 4 | 310.70 | 230.75 | .774 [.704,.851] | 1.031 [.929,1.144] |
| Text | 1 | 286.30 | 304.80 | 1.059 [.979,1.145] | 1.015 [.950,1.084] |
| Text | 4 | 148.70 | 151.10 | 1.068 [.971,1.175] | 1.014 [.909,1.131] |
| Wikidata | 1 | 497.70 | 525.85 | 1.008 [.940,1.081] | 1.016 [.965,1.070] |
| Wikidata | 4 | 205.95 | 211.10 | .994 [.921,1.074] | 1.028 [.959,1.103] |

Combined versus stock on random, CPU ratios .521 and .541. Ratios
of median RSS .760 and .756. The records gain comes from LF. The
incremental effect of the scanner on records is unresolved and its
point estimate is adverse at both widths.

**Combined test passed.** The upper wall limits below .95 on random
and both CPU gains meet the rule. No guard was triggered against fast
LF. **Scanner alone missed** the stricter exploratory threshold. Its
wall ratios to stock on random were .911 [.868,.956] and .904
[.834,.981]. Both intervals exclude one. Neither upper end clears .95.
See [every contrast](data/readers.txt), [raw rows](data/reader/rows.tsv)
and [binary pins](locked.sha256). No standalone adoption or queue signal.

## Checks and replay

[Direct tests](tests.rs) cover 1,148,928 lane/interval/carry positions
and deliberately damaged suffixes. Of 1,600 tested LUTs, 1,389 took
the certificate. All 33,600 run comparisons matched the same LUT with
spans disabled. They include 2,392 certified EOB stops, 3,870 certified
errors, 1,201 symbol-256 positions and 17,478 virtual-zero overruns.
[Full-output differential](data/errors.json) covered 3,462 input and
thread pairs on all four binaries, including corruptions, truncations,
error locations and the delivered prefix. [Both library suites](data/library.txt)
initially failed only the machine-policy assertion with five visible
cores on a four-CPU quota. On CPUs 0–3, 256 and 253 tests passed with
six ignored per suite. No speed result was repeated.

Rebuild from a full clone with the earlier source commits available.
Use a fresh build path, no Rust flag overrides and Python assertions.
The readers need 700a948305ea1afbc7ba16538bb327d17e0b2cd6 from #3527.
The mutation set additionally needs a1405d9c0828d858d85877c8ba040ed77d635ea8.
Use the same four files named random, records, text, wiki from the
[earlier input identities](data/reader/checks.jsonl). A new binary hash
requires a new local manifest and comparison, never a substitution in
the retained data.

~~~sh
root=$PWD
base=$root/target/span-replay
cd research/composition-probes/canonical-octet-spans
python3 -B readback.py data/reader | cmp - data/readers.txt
python3 -B compare.py data/mask-hold.tsv
python3 -B focused.py "$base/direct"
for a in stock mask
do
  python3 -B stage.py "$base/$a" "$a"
done
python3 -B compare.py "$base/check.tsv" --part hold --base "$base" --inputs "$inputs" --verify-only
for a in stock mask fused both
do
  python3 -B complete.py "$base/read" "$a" --build
done
~~~

The next physical question is whether both still beats fused on the
i9 after #3527 has been reviewed. Reuse [the exact sources](locked.sources),
with the four paid cells crossed at each width. Keep both primary inputs,
the records guard, SHA-256 preflight, exact output and the distinction
between the incremental and joint clocks. The LF overlay's B5 review
remains necessary. This branch makes no workstation reservation.
