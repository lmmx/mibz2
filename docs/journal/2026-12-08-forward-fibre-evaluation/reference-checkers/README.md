# Reference checkers from the fibre and spelling synthesis (8 December 2026)

These eight scripts preserve the downloadable reference implementations from the 8 December
discussion, byte for byte. They accompany the existing [forward-prefix checker](../fibre_prefix_check.py),
the [routing and spelling journal](../../2026-12-08-routing-and-spelling/README.md), and the
[consolidated level-one builder candidate](../../2026-12-08-level-one-builder-candidate.md).
They are semantic references, not production code, physical timing, a frozen benchmark
registration, or a substitute for the builder's full residual-table exactness gate.

## Replay

Run from this directory with Python 3 (standard library only, assertions enabled). All eight
scripts were replayed successfully on CPython 3.13.5 before archiving. The original source
formatting is retained. Some scripts use explicit row arrays, sorts, or scalar reference walks
to check the proposed constructions; do not interpret their running times as constructor costs.

```sh
for f in first_target_spelling_events.py birth_suffix_spelling.py chunked_birth_spelling.py \
    exit_rank_order_check.py interval_family_induction_check.py band_span_wavefront_check.py \
    family_tape_check.py tiled_family_emission_check.py; do
    python3 "$f" || exit 1
done
```

| Script | Replayed population (all assertions passed) |
|---|---|
| [first_target_spelling_events.py](first_target_spelling_events.py) | 57,842 exhaustive intervals + 2,000 random cases |
| [birth_suffix_spelling.py](birth_suffix_spelling.py) | 57,842 exhaustive intervals + 2,000 random cases |
| [chunked_birth_spelling.py](chunked_birth_spelling.py) | 19,493 exhaustive intervals + 6,000 comparisons on 2,000 random columns |
| [exit_rank_order_check.py](exit_rank_order_check.py) | 19,493 exhaustive intervals + 2,000 random cases |
| [interval_family_induction_check.py](interval_family_induction_check.py) | 10,277 first-level, 7,098 nested exhaustive and 2,423 random nested comparisons, depth up to 3 |
| [band_span_wavefront_check.py](band_span_wavefront_check.py) | 162,198 comparisons (158,323 arbitrary-permutation intervals, 2,000 random column intervals, 1,875 random nested intervals) |
| [family_tape_check.py](family_tape_check.py) | 3,548 inputs, 6,257 level comparisons |
| [tiled_family_emission_check.py](tiled_family_emission_check.py) | 10,222 comparisons, including the independent partition optimiser |

The interval-family script has no stdout when run as a script; its counters can be inspected
with `python3 -c 'import runpy; d=runpy.run_path("interval_family_induction_check.py"); print({k:d[k] for k in ("cases","checks","randcases","maxdepth")})'`.
All synthetic fixtures also reproduced their recorded counts, including the nested-versus-direct
comparison (41,911 versus 30,452 collective calls), the 8-byte payload's 535 overflow chunks,
and the bitmap-rank ordering's 1,856 synthetic exit groups.

For the level-one builder, start with the event, birth-depth, packed-chunk and exit-rank scripts.
They share the first-target coordinate convention. The other four scripts document the more
general interval-family and recursive-evaluation investigations. The earlier transient
backward-fibre and minimal-routing-alphabet checks were not retained as standalone downloadable
files; this archive does not purport to supply those original scripts. The journal reports those
checks separately. No real Wikidata timing or census is added by this archive.

## Original source digests

SHA-256 of the saved files, before repository transfer:

```text
c0d465a05ba8a2889bcfaf4d83cfc76276750ea60083548228d31308ceed4937  band_span_wavefront_check.py
e12863a408ffd364a66d792c9f3cfc9212e5fdf3f29d3ed41ed4ff5f6f1bc032  birth_suffix_spelling.py
836abce9473c3693862397fdaa3dbb39de5889ea87772c9d99362baeecc14b66  chunked_birth_spelling.py
83442341cb345753097ea512b4af48791ee91e4ba0aff23a75fe7f181c35684d  exit_rank_order_check.py
7ee52431de95edb2b1f8071e6865fd91db4bf98e6b545c80677071b2185bb044  family_tape_check.py
e02c767bb0346d76ee4c5957be4706d5d93e2eea2ccac800b94e3eaff0929bb4  first_target_spelling_events.py
2752a2e7cb348acd2f2373771853800076110445fe4340583537ac0d5e5c9215  interval_family_induction_check.py
8af8f4033e804dc3a96519177bfbb8ff631ee16300e81de296ec6016bba0fce2  tiled_family_emission_check.py
```

One change from the saved sources: `interval_family_induction_check.py` had no final newline, which the repository's end-of-file check requires, so one was added. Its digest above is of the archived file; the saved source's digest was `81e825103bca88c73d2bb1c80ef9f1886f068ef8976fffd31ebdea92fe51b318`. The script's content is otherwise unchanged and it replays identically.
