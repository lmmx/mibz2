# bench-output-residency-i9: registration

Frozen 23 December 2026, before any i9 data. Investigation `decoder-composition--direct-output-residency`.
Mechanism evidence. It decides whether arm R's patch (`../arm-r.patch`) becomes a production PR and whether any arm-O
depth earns a production build. It changes nothing by itself.

**Question.** On `decode_parallel`'s direct route at ten threads, fresh output every call:
(R) does building program-captured blocks with retained ranks shorten the call, now that the
constructor supplies the tour's metadata; (O) does passing one work buffer from stage to stage shorten
it further, by leaving fewer dead lines for the shared L3 to refetch?

**Arms**, one binary, switched at run time on v0.5.35's source (`../overlay.py`):

| arm | what it is |
|--:|---|
| 0 | shipped |
| 10 | R |
| 110 | R, and the tour tape is written over the dead queues |
| 210 | also: symbols are read into the same buffer |
| 310 | also: run records live there, under the later word tape |

**Cells.** Wikidata x4 and 1,200 distinct blocks (the objective); text-x8, text and random (guards).
Ten unpinned workers, 40 paired rounds, arm order rotated and reversed, default and jcc32 builds. Every
call's bytes are compared with a reference that is itself checked against libbzip2.

**Rule** (default build; `score.py`):
- R is GAIN if the 95% interval of call time against shipped is below 1 on both Wikidata cells and no
  guard is worse than 1.015 beyond noise. SLOWER if either is above 1 beyond noise. Else NOT ESTABLISHED.
- An O depth passes if, against arm 10, x4's interval is below 1, the distinct point is at most 1 and no
  guard fails. The shallowest passing depth within 0.003 of the best advances. If none passes, STOP.

**Predictions.** R 0.978 (0.965 to 0.99) on x4 and 0.988 (0.975 to 1.00) on distinct blocks; the VM
read 0.981 [0.969, 0.993] and 0.995 [0.980, 1.009]. Against arm 10 on x4:
110 0.997 (0.985 to 1.005), 210 0.990 (0.975 to 1.00), 310 0.978 (0.96 to 0.995), from 32 cycles a prevented
fill, which charges the whole 6.8% to refills and so is an upper estimate. LLC store and load
misses per block fall in the same order; if they do not, the replay's account is wrong whatever the time.

**Known limits.** Arms 110 to 310 are pricing prototypes (depth 3 lends raw memory) and could not ship as
written. A block arm 310 refuses is planned twice, which charges it about 2% of distinct blocks.
