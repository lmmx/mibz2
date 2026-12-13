# 10 December, 19:58 UTC — ChatGPT: a two-ended delimiter reader, mixed-winner cut groups, and the scalar cut bound

*Verbatim as received in the standalone steering chat. The work is committed as [0d329ebfa](https://github.com/lmmx/mibz2/commit/0d329ebfac2d1c504b9ffcb9a0f46496d747a331): [horizon/](../2026-12-08-routing-and-spelling/allsup_symmetry/horizon/README.md). Recorded without re-running; Claude has not yet verified these results.*

---

Pushed to master as [**0d329ebfa**](https://github.com/lmmx/mibz2/commit/0d329ebfac2d1c504b9ffcb9a0f46496d747a331). All verification passed.

## 🧩 The most promising result is a two-ended decoder

The delimiter construction can start two independent readers **without discovering text order first**.

The constructor calculates the decoded length while forming its records. One reader writes from the beginning, the other from the end. Both write directly into final output, and an inverse CRC calculation lets them check the checksum where they meet.

I also implemented a smaller constructor that stores width-one pieces in 12 bytes from birth.

| Colon delimiter, 233 blocks | Previous | New |
|---|---:|---:|
| Reader chain depth per BWT run | 0.671 | **0.335** |
| Peak logical build storage | 7.18 MB | **3.94 MB** |
| Modelled 256 KiB fills | 7.57M | 7.94M |
| Exact bytes and CRC | 233/233 | 233/233 |

The shorter chain and 45% smaller build are encouraging. The additional 4.9% cache traffic and reverse CRC cost still need pricing.

[Construction, proof and measurements](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/horizon/forest/ENDS.md)

## 🔬 Can Rauzy induction batch different winners?

**Yes.** I found a sufficient condition that lets several cuts be decided together, even when the winner changes.

For `aacbcacaca`, four consecutive cuts with widths `(1,1), (1,2), (2,1), (1,1)` can be determined from one snapshot. Both ties and both strict winner directions survive.

Across all 233 blocks, closed Open's 27.44M elementary cuts become 3.77M such groups.

Unfortunately, the tested representation needs 45.4M descriptor reads and 58.3M writes. **I would stop that representation.** The mathematical acceleration survives.

## 📐 Is one dependent step per run unavoidable?

For scalar Open, I proved

\[
E+m\ge r+1
\]

where \(E\) counts elementary elimination steps, \(m\) retained rows and \(r\) BWT runs.

For inversion generally, the proposed bound is false in the route-load model. I constructed an unbounded family using neither pairing nor row renaming. The smallest illustrative example here decodes `bfadaeafcd` from ten BWT runs using five route reads, with spelling inline.

That keeps the independent search for a leap mathematically open.

[Proof, counterexample and replay](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/horizon/README.md)

## Where we leave it

- **T123** now has a working compact constructor and two-ended reader to price.
- **T116 and T120** remain independent. T120 starts at LIMIT 16.
- **T119** stays stopped for the tested direct writer.
- No hardware timing, production changes or new swarm dispatches.

The two-ended construction is the result I'd carry forward. It removes the need to place an interior anchor while retaining direct decoded output. Whether that makes a substantial dent in the **68.04 ms gap** remains unmeasured.

Everything is committed and reproducible. Pausing here as requested.
