# Worker-count recalibration for the combined 0.5.25 candidate (packaging + OSF default-on)

The decoder pin is `a69b94ad602b01e528df4391b753a805e272710f` on master: the packaging exclude (#3252) plus OSF in the default
decoder (#3253). The base for the subsequent release preflight is 0.5.24 (`py-0.5.24`, `a62c6de6`),
the last published release (owner decision of 13 December 2026, "0.5.25 is measured against
0.5.24"; `release_preflight.py` resolves it after #3271). Run `bench-recalibrate-0525-osf` from
`bench/recalibrate-0525-osf`. The recipe verifies its decoder, Cargo files and
`.github/ci_scope.py` against the pin.

## Why the sweep is required

OSF changes what a worker costs on the default Open route. Its construction spells on the dead
tail of the block's output, and its paged tour changes the output walk. On the i9 it cuts
Wikidata worker CPU by about 10–12% at 8–12 threads and peak RSS by about 4% (#3269). That is
RELEASING §5c.1's "work per block" and "working set or scratch layout", so the sweep is
mandatory. It replaces, for this candidate, the sweep at `628eb52d`
(`docs/journal/2026-12-13-recalibration-0525-registration.md`, bundle `39bac95c…`, no adoption),
which is kept as evidence for the packaging-only decoder.

## Frozen design and prediction

Reuse that registration's design unchanged: the 0.5.24 design (`2026-12-02-recalibration-0524-registration.md`,
re-pinned by `2026-12-07-…-0524-a6a-…` and `2026-12-13-…-0525-…`). Only the recipe, output and
registration names and the decoder pin change. The recipe is `cec88ab8`'s, merged onto master
and renamed. Its harness (`examples/ab.rs`'s `mibz2-oce-` arms, `tests/recalibrate_arms.rs`)
is unchanged. The `ab` build uses default features, so every arm runs OSF.

Settings kept: pinned 4/6/8/10 and unpinned 4/6/8/10/12/16/20; the three corpora (Wikidata x4,
text, random); twelve paired rounds; the existing placements, settles and occupancy arms; each
placement one Holm family at alpha 0.025 with the existing wall, RSS, byte and validity guards.

Prediction, recorded before the data: OSF lowers per-block worker cost roughly uniformly at
8–12 threads, which moves every arm together rather than the knee. So every shipped reference
stays in both families, as at `628eb52d`. At pinned 4, lazy `mibz2-occ-3-12` may again gain on
Wikidata. Its text guard was SLOWER at `628eb52d` (1.0251) and failed §3.5 on 7 December. OSF
leaves text's route unchanged, so the prediction is a text-blocked FINDING again, not an ADOPT.
No MONODROMY prediction is computed (§5c.3); that is recorded as not run, not as agreement.

The rule applies unchanged. An ADOPT is recorded (C2) and needs its C6 review and a §3.5 PASS
on a retuned candidate before it ships. Until then the candidate keeps the shipped trims.

Record the physical bundle digest, run commit, decoder pin and both family verdicts. With no
adoption, the §3.5 preflight at the pin against `py-0.5.24` is the gate. Publication stays
blocked until `bench/release_preflight.py verify` passes on exact-pin evidence.
