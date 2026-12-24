# How the two walks preserve the bytes

Both enter at Segmented's run inversion in a disposable tree. The existing front must certify tiling and counts, the row count must match, the primary row must be valid, and the block must be 65,536 to 900,000 rows. The column, tiny, untrusted and Open cases keep their previous paths. No output or CRC is supplied in a paid arm. The normal reader performs RLE1, block and stream CRC, error reporting and delivery.

## Long translations

Records narrower in count than n/64 are eligible. This is an attempt criterion. For each maximal contiguous run [a,b) of the same byte c, the entry for a is the base of c plus the sum of earlier widths of c. Thus LF(a+i)=LF(a)+i. Joining adjacent equal records is exact even if the input records were split at 127.

If a band is revisited after h steps, let x be the row at the earlier visit and d the new row minus x. For each row r in the h-step path, compute the number of displacements by d that keep r in its own band. This is floor((b−1−r)/d) for d positive, floor((r−a)/|d|) for d negative and unbounded for zero. Take the minimum across the path, capped at the number of whole h-byte copies still wanted. By induction, on each such lap all the bytes agree and every successor, including the last, is displaced by that lap's multiple of d. The last successor can leave its band. No earlier path is reused across a jump. Copy the reversed word immediately to its left, doubling only complete repeats. Handle any remainder by continuing the walk.

Malformed columns can have disjoint cycles. A backward walk of n rows reversed need not agree with the forward primary cycle truncated at n. The final row must therefore equal the primary row. Otherwise return to the shipped fill and walk, which overwrite tentative output. This check was added before timing the candidate. For [0,1,0] from row 1 the period is two and n is three. A cycle closing early with length dividing n is fine.

The sum of single steps and examined path entries is bounded by min(4096, 2 × records). Every jump copies at least one byte and requires a new observed path before the next jump. A refusal is bounded, including a possible resize of the caller's output. On x86-64 the two temporary vectors request 16 bytes/record plus 8 bytes/credit at most, released immediately. No table or segmented scratch is needed on success, though a mixed stream can retain earlier allocations.

## Paired links

Round each nonempty F bucket to a multiple of 256 rows. Translate both ends of each LF edge by this increasing injection. This preserves every cycle. All live destinations fit below 965,280, leaving 512 high values as terminal indices. The table stores two 20-bit entries in five bytes, a low nibble then a high nibble sharing one byte. The constructor splits runs at F boundaries so no live source is placed in padding. Its speculative stores are overwritten by each next write, with the unfinished left partner retained and 16 bytes of end slack. Only the chosen anchor's 20 bits are changed after construction, retaining its original successor separately.

Start at mapped LF(p), emit F(current) and follow the mapped link. This is the same sequence as emitting L before each step from p. At a terminal, close the current segment without emitting the terminal's byte. That byte leads the terminal's own segment. The ordinary reverse join and primary-cycle repeat remain in use. The segment buffers and starts belong to the existing decoder. The packed vector is per call. A previous ordinary vector can remain resident. Report packed bytes separately from peak RSS.

## The footprint ledger

Skipping a table affects accounting. The original allocation sampler correctly reported the run route, then charged all of those calls for a T-vector. On a fresh all-periodic stream that wrongly requires positive capacity when there has been no fill. The diagnostic in `ledger.py` makes a separate disposable copy. It records a successful translation explicitly under test or trace configuration, through each wrapper. Reset on entry and set only on a successful return. Only a run route can have that flag. WorkerNeeds skips the T-vector request for those calls and keeps every earlier high-water mark. This comes from the actual branch taken, independent of the measured capacities. The run output allocation and retained segment metadata are still checked. Short-lived band and path storage are charged separately above.

Keep all table-capacity and bogus-capacity assertions. At 99,992 and 100,000 rows, add coverage for the original periodic case at zero T-vector capacity on Segmented. Exercise the same two lengths with a deterministic noisy binary letter interleaved with a separator for the original eight-row AVX2 slack and growth witness. Require the indicator on the expected calls and through the Cells fallback. The test-only ledger does not enter either timed binary.

## Test and compatibility boundaries

The experimental copy uses `Option::is_none_or` under the pinned 1.99.1 compiler. The published crate still declares Rust 1.80. A production transfer would need the equivalent `map_or(true, ...)` or a match and a separate minimum-version check. No public trace API change is proposed. The private diagnostic copy adds one flag to a sample. An adoption would have to review how to expose that information without breaking existing consumers.

The 251-letter pattern and rotated 238-letter phase require no external reference on the workstation beyond the generated streams and the ordinary independent decoder. In the additional [route check](results/pressure-guards.txt), each of w6, w10 and the planner at ten hit all 88 phase blocks and none of the 431 Wikidata blocks. These are path and byte checks only. There is no retiming of the held phase at these placements.
