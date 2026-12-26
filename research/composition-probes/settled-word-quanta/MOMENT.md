# F13. Raw flags and a final CRC seed from the same vectors

The [F12 ranking](DIRECT.md) at 2a08232fe selected three designs.
Each assigns its address at the time of producing a raw word.
FIUW8 and OIUW8 also generate a CRC seed from the same load
that feeds the interior-quartet comparison. FWUW8 keeps the
ordinary raw checks and generates the seed in final preparation.
FIUW8 and FWUW8 share the F10 fixed head. OIUW8 uses its tape.
All use eight-code groups. [The driver](direct.py) modifies only
a disposable checkout of 1e842bc17. No library files are changed
in this branch.

## Representation and recovery

[These cursors](direct_layout.rs) occupy no additional bits of the
page tape. At each short insertion assign the next cells of the
width class, store a complete 16-byte slot there and preserve the
ordinary slot and tag at that code. A raw spill appends an ordinary
slot and disqualifies fast emission. Kept literals have two copies
so the original emitter, the next block and the editor all have
the representations they need.

The [seal proof](SEAL.md) bounds the highest raw code below 65535.
A slot needs no later rebinding. Reconstruct dense numbering only
for an already over-budget native dictionary or for exhaustion
of the edited code space. The literal table precedes every other
slot. The first occurrence of each raw nonliteral in band order
is its original insertion. Later duplicates of a LONG reuse it.
On the cold path reconstruct both directions from those appearances
and translate the bands and interior metadata. Before first wiring
no rows need translating. After a failed edit use the restored rows
to change only their high bits, and retry on the dense image. On
second refusal restore both the original sparse image and links.
Check the exact dense count. As in F7 keep the initial dense count
for the deferred route test and the actual stop for the code range.

The width returned by an edit is final only upon success. Reuse
the reversion vector for redirection as in F10. The recorded end
of the raw suffix divides the seed sources. Appended LONGs
always get a newly computed seed. A word longer than 16,384
rejects the optimized route. Unchanged LONG flags in the dedup
table reuse the original seed. The original low eight bytes of
each LONG slot still name the same tape interval.

## Inverse seed proof

Use the same unreduced convention as [F4](TRIALS.md). Write
B for x⁸ in the quotient by the CRC polynomial. Let W have L
bytes. Every big-endian 16-byte chunk P at byte position j
contributes P times B^(L−j−16) to CRC(0,W) divided by x³².
Pad the last chunk **on the right** with zeros. Multiplication
by B^(−L) cancels the absolute length in every term, including
that last one. B is invertible because the polynomial has
constant coefficient one. Thus the seed is simply the XOR
of P times B^(−j−16) over the chunks.

[The implementation](moment.rs) keeps 1,024 pairs of factors
for j = 0, 16, …, 16,368. The low and high 64-bit halves use
B^(−j−16) and B^(−j−8), respectively. Each product has degree
at most 94. Reduce just the accumulated high half by multiplying
it by B⁸ and XORing it into the low half. The result fits 64
bits and represents the same residue. Use one unaligned load
ending at the actual last byte for a remainder r. Shuffle
destination byte i from source 31−r−i for i ≥ 16−r, and set
the rest to zero. No word needs its own pad, overlap grant
or scalar CRC tail. [The oracle](moment_oracle.rs) uses long
division and the ordinary bytewise CRC on L+4 zero bytes to
compare each seed to a complete direct evaluation on W.

## Quartet proof

For adjacent equality e[i] test W[i] = W[i+1]. An interior
quartet starting at i is exactly the conjunction of e[i],
e[i+1] and e[i+2] for i + 4 < L. There are L−2 edges to
examine, positions 0 through L−3. For each complete group of
16 edges compare the ordinary seed load with the vector at
one byte later. Preserve the final two bits from the previous
group below the new mask. Check for three consecutive set bits
by shifts of one and two. Initially the carry is zero. For a
nonempty last group read two complete vectors ending at L−3
and L−2 inclusive, and move the needed high bits down before
combining with the carry. The last byte belongs to the separate
capped suffix test. A quartet ending at that byte alone must
not be classified as interior. There is no early exit once
computing a seed. The price charges the complete work even
when the original scan stopped.

## Bounds at emission

Prepare the actual maximum of all rounded LONG widths, including
changes, with a minimum of 128. The block needs 4,096 plus that
maximum available at each view entry. At most 255 full shorts
precede a LONG, so the whole rounded copy fits. Keep the clamped
u16-offset view for the initial stores, the checked ranges for
continuations and the fallback on all remaining page tails.
Every continuing copy emits precisely one action as in F10.
The block CRC consumes only committed bytes. Width-zero edits
and future speculative stores cannot enter the sum.

## Result across all three designs

[Every block](results/f13/work.json) agrees across the two layouts
and both AOT and portable verification builds, with all bytes and
every route, starting position, accepted Program, CRC and compressed
endpoint checked against the unmodified decoder. [FIUW8](results/f13/verified-FIUW8.txt),
[FWUW8](results/f13/verified-FWUW8.txt), [OIUW8](results/f13/verified-OIUW8.txt).
Each build also compares the fresh ten-worker direct and public outputs,
checks 452 adversarial boundaries and checks the full result of the
425-case suite including 401 errors, 402 refusals and 198 budget
queries. These are overlapping counts. Byte-for-byte case record
SHA-256 is `ced3dccff72121dffb09be4d131889fd213b9bd00ecc9b573f5effb6d1243722`.
[AOT](results/f13/deep-aot.txt) and [portable](results/f13/deep-portable.txt)
seed and quartet comparisons cover lengths 129 through 16,384.

| Input | Blocks | Programs | Used | CRC output reads saved | Products saved FI / FW |
|---|---:|---:|---:|---:|---:|
| Wikidata training | part of 431 | 117 | 113 | 44.43% | 41.29% / 41.32% |
| Wikidata held | rest of 431 | 116 | 106 | 39.36% | 36.01% / 36.15% |
| c07 | 372 | 358 | 1 | 0.14% | −0.85% / 0.13% |
| c06 | 400 | 368 | 8 | 0.67% | −0.33% / 0.63% |
| c05 | 462 | 387 | 6 | 0.44% | −0.69% / 0.40% |
| c04 | 462 | 374 | 14 | 1.38% | 0.43% / 1.31% |

The denominators are Program work, with full stock cost for
disqualified Programs. They include speculative raw seeds and final
seeds on changed words. OI uses the same counts as FI. The 198 other
Wikidata blocks still have to decode. The block counts for x4 are
1,724 blocks, 932 Programs and 876 eligible. Reads in the CRC stage
fall from 209,691,304 to 121,815,392 bytes per copy, with products
from 26,136,448 to 16,031,806 in FI. The public output of one copy
is 209,700,196 bytes. No copy, CRC or output cost was removed for a
block that did not qualify.

At training, 8,006 raw words receive a joint seed as predicted.
FI's held count is 8,160. The poor admission on the unrelated
streams matters. Generating the seed early still does arithmetic
when the final width classes do not fit. FW avoids that arithmetic
and has a lower central gain on Wikidata. Keep its alternative
visible if speculation proves expensive.

[Uninstrumented binaries](results/f13/arms.jsonl),
[copy and CRC paths](results/f13/routes.json),
[producer paths](results/f13/producer.json).
All pairs share their Cargo.lock and feature settings. Counts are
instructions along compiled paths, independent of time.

| Design | Eight shorts D / J | First extra 64 D / J | Regular / jump D | Regular / jump J | SWAR insertion increment D / J |
|---|---:|---:|---:|---:|---:|
| FIUW8 | 68 / 71 | 96 / 100 | 27 / 69 | 27 / 72 | 24 / 28 |
| FWUW8 | 68 / 71 | 96 / 100 | 27 / 69 | 27 / 72 | 24 / 26 |
| OIUW8 | 68 / 70 | 99 / 104 | 27 / 69 | 27 / 72 | 24 / 28 |

The eight shorts have no stack traffic. The first extension in
the O build misses the 96/100 forecast. SWAR insertion misses
the ≤25 forecast on J in all three. The isolated seed costs 9
instructions per full vector and the joint seed and flags cost 23.
No grouped copy calls memcpy. The 28-instruction regular variant
survives as well. Charge every overrun without giving extra credit
for an unexpectedly small path.

[Static projections](results/f13/prices.json) give x4 milliseconds
saved after the shared composition adjustment. Stress credits only
90% of removals and charges 125% of additions.

| Design | Training D / J | Held D / J | Held stress D / J |
|---|---:|---:|---:|
| FIUW8 | +0.646 / +0.396 | +0.430 / +0.188 | −1.012 / −1.371 |
| FWUW8 | +0.600 / +0.345 | +0.389 / +0.141 | −1.029 / −1.396 |
| OIUW8 | +0.616 / +0.351 | +0.407 / +0.150 | −0.991 / −1.370 |

**Choose FIUW8.** Its smaller training gain is largest. That
selection uses the published training rule and leaves the weaker
held layout at +0.188 ms, inside the −0.20 to +0.25 prediction.
The sign is sensitive to costs. Only the [registered physical
comparison](i9/README.md) can resolve a time advantage.

## Reproduce

Keep the [F10](WIRE.md) and [F11](SEAL.md) fixtures, traces,
current control and reservation tables in the same SQ_DIR. Add
the c04 fixture with `lab.py --chunk c04` and both traces with
`census.py --corpus c04`. Produce the c04 F4 reference rows as
for c05. The build scripts use rustc 1.99.1 and an offline locked
cache including safe_arch 0.7.4. Use a disposable checkout when
regenerating the guard receipts.

```sh
set -eu
python3 "$p/direct_inputs.py"
python3 "$p/direct.py" code --arm control > "$SQ_DIR/f13-ctrl.out"
python3 "$p/direct.py" code > "$SQ_DIR/f13-code.out"
python3 "$p/direct.py" verify
python3 "$p/direct.py" verify --portable
python3 "$p/direct_checks.py"
python3 "$p/direct_routes.py" > "$SQ_DIR/f13-routes.json"
python3 "$p/direct_producer.py" > "$SQ_DIR/f13-producer.json"
python3 "$p/direct_screen.py" --routes "$SQ_DIR/f13-routes.json" \
  --producer "$SQ_DIR/f13-producer.json"
for abi in aot portable
do
  root="$SQ_DIR/v4-verify-FIUW8"
  if test "$abi" = portable; then root="$SQ_DIR/v4-verify-portable-FIUW8"; fi
  "$root/target-$abi-D/release/sq_driver" deep
done
```
