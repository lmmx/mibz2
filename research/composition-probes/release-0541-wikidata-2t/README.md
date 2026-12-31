# 0.5.41: Wikidata at two threads, measured once more

Claim: `release-0-5-41`. The code is unchanged.

0.5.41's release preflight (`bench-release-preflight/20261230T093252Z-3445959c7edb`) returned VALID FAIL
on 30 December 2026 because of one cell: the streaming reader on Wikidata at two threads, 1.0214
[1.0027, 1.0404] over 12 rounds. No other cell was slower beyond noise. That FAIL stays as recorded.
PERFORMANCE-POLICY section 2 allows a flagged primary loss one re-run: "if it shows again, it stands".

**This run is not authorised by its registration.** RELEASING section 3.5 stops the release at a VALID
FAIL. It is queued only if Louis chooses it on the question recorded in the claim's `needs_louis`.

## What the preflight could not settle

The candidate's 12 walls run from 115.6 to 127.1 ms and the base's from 116.6 to 122.1 ms. Five of the
candidate's runs used 5% to 7% more CPU time than the median of its others, and none of the base's did. The candidate was
4.1% slower in the six rounds where it ran second and level where it ran first. CI's three paired
Benchmarks read the cell level. #4171 changes some code this reader runs, with 0.9% fewer instructions on
this input, so neither a real effect nor chance is excluded.

## Registration (frozen before its data)

`bench-release-0541-wikidata-2t-i9`: candidate `4e16f514` against v0.5.40 (`432979e7`), the preflight's
Wikidata file (sha256 `82f65ace...`), 2 s settle, `--spread` placement and held spinner, at two threads only.
640 paired rounds in eight batches, about 60 minutes. Both arms run through `child.sh`, where the
preflight's candidate was the runner itself. At the preflight's spread (0.029 on the logarithm of a round's
ratio) the 95% interval is about 0.23% either side.

`score.py` puts this cell in place of the preflight's and keeps that run's other 15 Wikidata and text
cells (`preflight.json`). `bench/primary_tradeoff.py`, the policy's own definition, judges them together.

- **CLEARED:** Wikidata at two threads is not slower beyond noise.
- **STANDS:** it is slower beyond noise, by any amount. A Wikidata loss is never delegated. The release
  stays held.
- **UNRESOLVED:** the interval's half-width is over 1%. The release stays held. There is no third run.
- **INVALID:** a missing, repeated, failed or unregistered run, or hashes that disagree. It is repeated
  only for a named, fixed cause.

The ratio by run order is printed for information. It decides nothing.

CLEARED does not turn the FAIL into a PASS, and `bench/release_preflight.py` does not read it. The release
then proceeds only as an exception under RELEASING section 3.5, on Louis's own recorded choice that a
CLEARED recheck publishes, citing both runs.
