# 0.5.38: text at eight threads, measured once more

Claim: `release-0-5-38`. The code is unchanged.

0.5.38's release preflight (`bench-release-preflight/20261225T163929Z-bfca5ad95a3c`) returned VALID FAIL
on 25 December 2026 because of one cell: text at eight threads, 1.0310 [1.0010, 1.0619] over 12 rounds.
Wikidata was 4% to 6% faster from 8 to 20 threads, and no other primary cell was slower beyond noise.
That FAIL stays as recorded. PERFORMANCE-POLICY section 2 allows a flagged primary loss one re-run: "if it
shows again, it stands".

**This run is not authorised by its registration.** RELEASING section 3.5 stops the release at a VALID
FAIL. It is queued only if Louis chooses it on the question recorded in the claim's `needs_louis`.

## What the preflight could not settle

The interval's lower end was 0.1% above level. The two builds' 12 walls overlap (19.5 to 21.8 ms and
19.2 to 20.4 ms), CPU time was also 3.1% higher, and 10 of 12 rounds were slower. #4025's own i9 run,
of a different pair and a smaller text file, read 1.013 [0.989, 1.038] in this cell. These do not say
whether the loss is real.

## Registration (frozen before its data)

`bench-release-0538-text-8t-i9`: candidate `1167b7d6` against v0.5.37 (`72607217`), the preflight's text
file (sha256 `dfdb0c7c...`), 2 s settle, `--spread` placement and held spinner, at eight threads only. 640
paired rounds in eight batches, about 55 minutes. Both arms run through `child.sh`, where the preflight's candidate
was the runner itself. At the preflight's spread (0.046 on the logarithm of a round's ratio) the 95%
interval is about ±0.4%.

`score.py` puts this cell in place of the preflight's and keeps that run's other 15 Wikidata and text
cells (`preflight.json`). `bench/primary_tradeoff.py`, the policy's own definition, judges them together.

- **CLEARED:** no primary loss beyond noise, or one inside the delegated envelope. With these Wikidata
  gains, that is a loss of at most 1.5%. Any loss beyond noise is still reported in the release notes.
- **STANDS:** a larger loss. The release stays held.
- **UNRESOLVED:** the interval's half-width is over 1%. The release stays held. There is no third run.
- **INVALID:** a missing, repeated, failed or unregistered run, or hashes that disagree. It is repeated
  only for a named, fixed cause.

CLEARED does not turn the FAIL into a PASS, and `bench/release_preflight.py` does not read it. The release
then proceeds only as an exception under RELEASING section 3.5, on Louis's own recorded choice that a
CLEARED recheck publishes, citing both runs.
