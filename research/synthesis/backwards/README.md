# Route before histogram by turning the return around

12 December 2026 · [Mathematical object](PLAN.md) · [Run scan](back.rs)
· [MTF fusion](front.rs) · [Context](../INDEPENDENT.md)

The local name really can carry the entire short-run part of the inverse
before the final histogram. **The fully paid trial rejects it in this
form.** It still gives every single-letter emission a separate name.
A different observation of a stretch of letters is called for.

## Two actual acquisitions

In the ordinary record stream each retained position s, in L order,
gets one provisional 32-bit name (a,j), with byte a high and local
thin occurrence number j low. From a run write a ramp of sixteen such
names at the next free position and commit only its actual length.
The short variant tries a ramp of four for widths through four. The
thick path rejoins continuations, records thick endpoints as usual,
and emits just a singleton at a protected primary inside a thick run.
At the end of the block a letter table adds base[a] minus a times
2²⁴, modulo 2³², to get a rank in T in [the plan](PLAN.md). The
T-order word bands now read consecutive slices of names, resolve the
letter-dependent offsets and write the edges in T order. The letter
histogram is also sufficient to place all the thick intervals in
the existing induction. Nothing external supplies it.

Equivalently, fuse the acquisition into the existing AVX2 front
at its two counter updates. Replace the counter by short and wide
totals. Need a position only for a wide run, where m retained
positions plus total previous wide rows give that position. Start
the retained mark at p and decrease it by all wide rows discarded
before p, at most one exceptional split. This leaves the short path
unconcerned with p. Carry the ordinary CAP records too for fallbacks,
the normal route decision and the existing worker API. If two MTF
events in a row have equal values, do not use the fused data.
A scalar retry clears readiness. Copy the small list of thick strips
to the induction arena. No separate test for distinct neighbouring
records when the successful log already established this. For the
consumed columns, no letter queues, second Run scan or global thin
addresses in the worker front. The extra work is paid even on columns
which cannot use the result.

The reference graph and old graph are conjugate after inverting one
of them. Each ordinary edge from s to QH(s) is read from t=H(s)
to Q⁻¹(s) in the new coordinates. At t it carries exactly the
ordinary word for s. Thus from Q⁻¹(p) the last ordinary word is
encountered first. Reverse the order of segments **and** the order of
IDs within each segment. Use the existing forward spellings and
the ordinary dense RLE1 and CRC. The same [segmented tour](../replication/README.md)
certifies coverage, a single orbit and the total length. The original
constructor is still available for refusal, including the case of
a short orbit. On a failed fused tour we can also pay a repeated
attempt on the records. The code is experimental and confined to a
scratch archive. It adds no unsafe operation.

## Verification and observations

On all 233 large blocks, [both](fused.txt) [checks](admitted.csv)
see 26,567,581 retained positions, 755,021 wide strips, 827,858
terminal-refined bands and 30,752,512 speculative advances, one copy.
The fused front issued 15,141,602 run events. The maximum additional
tape capacity is 262,144 words, **1 MiB per worker**, plus at most
16,384 words of stored strips in the log. Actual advances depend on
placement of the seeds, hence on direction. The capacities column
depends on scheduling. [The independent auditor](check.rs) reconstructs
the ordinary dense Ψ and checks the first retained return and spelling
for every retained start, even off the marked cycle. It is not in
timed builds. On [40,526 cases](synthetic.txt) including arbitrary
binary and ternary columns, long runs, fragments and cycles it also
checks the tiny tables. The initial test only exercised the arcs
there because of the large-block guard. The final confirm build
relaxes that guard for direct tests of the internal function, including
128 segmented admissions, compared bytewise with an ordinary forward
construction. No change to production admission.

Four separate binaries in the archived pool. [Certification](cert.txt)
checks x1 with libbzip2, then every byte and block boundary on x4 with
no pool fallback at 1, 3 and 9 workers. [Altered streams](altered.txt)
agree on all 37 inputs, a concatenation and 225 alterations. These
tests do not prove compatibility on all malformed inputs. All
timings pay the scanner, worker, block and stream CRC, delivery,
and the ordered fold 594502867facfb94 on 838,800,784 bytes. Matching
rustc 1.99.1, Skylake code generation, Xeon VM with a four-core quota.
No i9 inference.

[Raw](timings.csv) · [Paired medians, ranges, wins and CPU](ratios.txt).
Ratios to the **forward tour**. Separate processes, one warmup round,
balanced positions, 16 rounds at three workers and 8 at one and nine.

| Workers | Forward ms median | Names from records | Short ramp | Fused |
|---:|---:|---:|---:|---:|
| 3 | 791.28 | 1.0652 | 1.1127 | 1.0749 |
| 1 | 1940.65 | 1.0575 | 1.0795 | 1.1072 |
| 9 | 1309.79 | 0.9374 | 1.0662 | 0.9795 |

At three workers the first two constructions lost in 16/16 and
14/16 pairs, the fused one lost in 15/16. Fusing versus scanning
the records was 1.0054 paired. Oversubscription at nine gave large
variance and no reliable win. No attribution of time to one mechanism
is justified by this cross alone. The change removes enqueues but
introduces letter-specific resolution on every name, larger scratch
and a different order. It keeps the whole induction and all 26.57M
visits, of which roughly 21.67M give a single literal. Next change
the unit at which we answer a routing question.

## Replay

Use a clean scratch directory w and data from the [fixture
recovery](../diagonal/replay.sh), including gold from bzip2. Here
and in the earlier studies the archive is based on the exact source
audited by the tour adapter.

~~~sh
bash build.sh "$w" control
bash build.sh "$w"
"$w/audit_sk" "$data/wiki.bz2" verify "$w/check" 2>"$w/audit.log"
cmp "$data/gold" "$w/check"
python3 admit.py "$w/audit.log" >admitted.csv
bash synthetic.sh "$w" >synthetic.txt
bash build.sh "$w" fused
bash trial.sh "$w" "$data"
~~~
