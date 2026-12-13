claim: decoder-composition--osf-production-port
by: claude-code
outcome: done
evidence: origin/evidence:osf-pshl-composed/run-20261213T185355Z.tar.gz (a77fc28162b65e4ef19c4aeff8893bc4e26bd94d, SHA-256 b1c3ae05d1c93bb3ab0310cb7c4b8ad4015f9b47fb34b2454bf213b0899798fd), receipts/bench-osf-pshl-composed/20261213T185350Z-d773975be6ff/, [result](../../research/composition-probes/osf-production-port/composed/README.md)
verdict: VALID. `OSF` advances under the frozen rule. Incremental discovery at the stock window adds nothing to it. At the 2W window, discovery cuts peak RSS 19% and DRAM a further 7% on top of `OSF`, but it costs 9% wall at 10 threads (COSTS).

**Checks:** receipts read (exit 0), clean i9-10900K, pin d773975b, bundle SHA-256 verified, and the grid complete: 504 timed, 36 exact, 48 damaged, 18 IMC, no arm disqualified. The frozen scorer, re-run offline from a clean checkout of the pin, reproduces `outcome.txt` byte for byte. No rerun.

**Primary cell:** Wikidata ×4 at 10 threads; `S`, PSHL on today's decoder, ran 152.67 ms.
- **`OSF` (the `src/` port with its exactness repair):** 130.69 ms, 0.8582 [0.8457, 0.8708] with 12/12 wins, 6.42 GB/s. DRAM −11.4%, peak RSS 0.992, 0.894 at 20 threads. This replicates #3213's overlay (0.8563).
- **`OSFI` (4W):** 0.8595, tied with `OSF` (1.0016 [0.9864, 1.0170]). Peak RSS and IMC are unchanged against `OSF` (NEUTRAL).
- **`OSFI2` (2W):** 0.9350, a paid win against PSHL and the only arm below it in both peak RSS (0.798) and DRAM (0.820). Against `OSF` it trades wall for memory: 1.0895 [1.0564, 1.1238] wall, RSS 0.806, IMC 0.926 (COSTS). At 20 threads it is the fastest arm measured (0.842 against `OSF`'s 0.894).
- **Discovery alone** replicates #3233: `SI` is neutral (0.9929), and `SI2` is a PAID-LOSS (1.1077, RSS 0.810).

**The owner's joint question:**
- Reduced worker scratch and incremental discovery relieve *different* memory costs: `OSF` removes worker DRAM traffic for free, and discovery removes peak RSS only through the narrow window.
- They do not combine for free at ten threads.
- The narrow window's wall cost reverses under oversubscription.

**Next:**
- Advance `OSF` (stock window) to off-Wikidata confirmation at PERFORMANCE-POLICY's thread counts, before any C6 step. A CI job for `out-scratch-flat` is a pre-adoption item; `.github/workflows` is protected under RULES D.
- A thread-count-dependent window (narrow only when workers oversubscribe the cores) is the justified next lever. It is a distinct experiment, not a rerun.

The completed queue row is removed here; the bare ready tag waits for the guarded batch `retire`.

Utility: 4 | Replicates the 22 ms paid win from compiled `src/` code and answers the joint memory question with a measured trade and its thread dependence.
