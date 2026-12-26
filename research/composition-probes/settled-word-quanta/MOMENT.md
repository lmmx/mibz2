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
