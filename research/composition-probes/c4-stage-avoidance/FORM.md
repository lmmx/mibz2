# What the observer checks

The first price is frozen in [PRICE-FIRST](PRICE-FIRST.md). This is the
proof and one structural correction at the column-count stage, before
timing anything. All times in the read-only collector include file I/O
and audit work and are unusable as speed evidence.

## Section and orientation

Take stable, zero-based, exclusive-count LF on the whole last column,
with S the front's retained rows and T the removed strips. The front
retains the primary p, so m = |S| is positive. LF is a permutation.
Every cycle meeting S alternates single S sites with possibly empty
strings of T sites. Mark the site **after** each S site, B = LF(S).
On such a cycle each marked site leads to the next S site z by taking
only thick steps, possibly zero. Each z is used once. The positive
strings start at E = B ∩ T and end just before S ∖ B. A zero string
leaves z in B ∩ S. Thus z is a bijection B → S. The step
b → LF(z(b)) permutes B. Its label is the thick word in encounter
order followed by L[z(b)]. For e in E move the instruction belonging
to z(e) to e, including its occurrence ordinal. **Its address uses
the ordinal at the terminal, never the ordinal at the entry.** Source
and destination sets are disjoint. No change is needed at B ∩ S.

The first symbol is L[p]. Starting at LF(p), the new labels then
concatenate to the ordinary reverse text starting one byte later.
On a full cycle the last byte of the final label is the duplicate L[p].
Drop just that byte, keep any preceding thick word, and reverse by
placement. In particular p need not be in B. There is no end sentinel
added to the alphabet. A cycle wholly in T never meets p. Total label
length equals n less those disconnected rows, regardless of where p
lies. A short root cycle, even if all other cycles meet S, is possible.

The independent [finite model](model.py) checks **all** nonempty S,
every p in S and every binary column up to length 9 and ternary column
up to length 6. The [counts](data/finite.txt) include nonintegral last
repetitions, marks outside B and mixed terminal letters. Repeating and
clipping the marked cycle is only a check against dense LF. A candidate
would have to use the release fallback on failed coverage, before
accepting a length, publishing output or deciding a malformed input.

## The exact shared work

In one strip LF(x+i) = LF(x)+i for consecutive positions in that strip.
For the leftmost unassigned e in E, bound d initially by the remaining
consecutive E interval. For each thick step reduce d to the minimum of
itself and the remaining length of the current strip. Finally restrict
it to the remaining length of the thin gap containing z. Induction on
steps proves the same sequence of strips at offset i for 0 ≤ i < d.
The d-th offset either lacks an entry, crosses a strip boundary or
misses the gap. This is maximal **for this partition and translation
rule**. The d letters at z can be different. Charging one name per
interval or assuming d equal terminal letters would be wrong. Nor
does counting distinct words pay for locating them.

On a full cycle, ∑d = K, ∑dh = n−m, and ∑h = H is the exact number of
thick steps in this discovery method. G is the number of intervals.
No unit-cost predecessor data structure follows from those equalities.
The counts give full credit for sharing. Membership of B is determined
by the complement of the thick LF image intervals. Ordinary source and
target coordinates in each interval are consecutive.

[geometry.rs](geometry.rs) recovers L from the observed queues and
strips and rebuilds the stable LF independently. The stock graph gives
only check totals. Every thick site is marked once, every terminal hit
once, every offset compared with its own dense LF, and every right
break checked. Independently, walking p must visit a full cycle. RLE1
is decoded byte by byte against the reference slice at the published
block offset. Wide-word visits and their total bytes must also match
the pre-edit release. This census deliberately uses dense arrays and
hash tables. It supplies no timed constructor or decoder.

## A retained failure

The first [observer assertion](data/first/error.txt) equating retained
mass to n failed on bit-3840-128, after 60 case/layout comparisons.
[Reverse patch](data/first/reverse.diff) recovers the failed hook.
Its valid observations, binaries' hashes and partial results stay
beside it. Only the observer's total-mass assertion was replaced with
a witness. [record.py](record.py) independently decomposes the column
into LF cycles for every such witness. The [new ledger](data/parity.tsv)
shows 21 omitted cycles of length eight at block 1 in both layouts.
The stock outcome is BlockCrc at bit 336. Treating the missing 168
rows as a new decoder error would change behaviour. The complete
corrected observation matches all prior cases and all original valid
column bytes. This proves observer parity, not a fast path's parity.

## One packing correction

At 13:42 UTC the first 334 of 928 D rows had three blocks over 3,839
pairs and their largest byte population was below 524,288. Keep the
original 20+12 screen with a reserved stop code. Also price exactly
one correction. Use **19 ordinal bits and 13 name bits** when every
letter has ≤ 2^19 occurrences and the dictionary has ≤ 7,935 pairs.
Allow 256 literal names and one stop name in both. Fallback otherwise.
The largest ordinal is one less than the population. Full row numbers
still need 20 bits. The extra bit only works in the deferred representation,
where a second load adds the base indexed by the name. A materialized
absolute next row cannot use this trick.

The front cannot know the final population or number of pairs. It
can emit (letter, ordinal) while checking the cap, then install names
at crossings. Charge stock service on cap misses as an optimistic
screen, with zero speculative loss. A real fallback must retain a
replayable front or restart and pay the discarded work. A 64-bit
version is a space sensitivity, with no assumed speed premium.
