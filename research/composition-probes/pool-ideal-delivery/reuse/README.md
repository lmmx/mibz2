# Does block size explain avoidable output writes?

Second paid variant under the parent registration. The consumer is still the shipped
compact reader on the same default-feature tree, Rust 1.99.1, with the same byte,
error, ordering and memory safety contract. This is a local engineering comparison.
It leaves the frozen physical plan for #3437 untouched.

## Pre-data decision

The ledger in `../../pool-output-writeback-bounds/blocks_x4.tsv` alternates hundreds of
tiny outputs with full blocks. When a worker receives a tiny output from the shared LIFO
for a full Open block, `Open::construct_capped` grows its initialized length to the row
count plus sixteen. That operation zeros the extension even if the allocation already
has sufficient capacity. #2807 kept buffers near their writer and lost locality.
Here the question is whether preserving initialized lengths can avoid these writes
while keeping the most recent available buffer within each size.

Model 1,724 tickets in order on the SHA-verified Wikidata x4 corpus, at each fixed
delivery lag 1 through 36, the full production window. Return ticket i minus the lag
immediately before admitting ticket i. Charge a conservative 800 KiB of potential
initialization on a missing or short buffer for each full block. A full output means
at least 800 KiB, a short output at most 4 KiB. Require every sample to belong to one
of these two groups. Report logical bytes, never a claim about DRAM or actual ordering.

Compare the shared stack, a supplied correct size class, and a hint using only a gap
of at most 4 KiB of compressed data until the next candidate or end of input. Classify
returned buffers by their decoded length. Use the newest matching size first. When
none matches keep at most one spare of the other kind, drawing the newest mismatch
otherwise. Preserve the global window cap. Keep the unchanged writer-affinity path for
the earlier research arm. The hint influences recycling only, never correctness.

Build that paid change only if the hinted and supplied policies each save more than
10% of decoded bytes in more than half the lag scenarios. Stop this approach otherwise.
Require the same 132 stress and error comparisons as the main study. Time the paid
candidate and control in two matching pairs, Read and lending, with 3 threads and the
same 2 workers and 8 slots as the engineering screen on Wikidata x1. Use eight complete
rounds in one collection, fresh processes shuffled with seed 20261215 times 1000 plus
the round index starting at zero. Check both untimed passes as in the parent registration.
Any incomplete arm, wrong output, failed stress check or timeout voids the comparison.
Report paired geometric wall ratios and Student 95% intervals for each API, and peak
process RSS. Recommend a subsequent independent physical comparison only if at least
one upper bound is below one, neither lower bound exceeds one and neither median RSS
grows by more than 5%. VM results carry no adoption weight. No tuning on the times.
Budget ends at the parent deadline, 11:46 UTC on 15 December 2026.

## Model evaluation and a mechanism check

Registration `d53787f66`. The hint made zero class errors on this corpus, whose 792
small and 932 full outputs have disjoint compressed sizes at the chosen threshold.
Both policies met the 10% rule in 36 of 36 scenarios. Between the shared and hinted
stacks the modeled differences range from 94,208,000 through 618,496,000 logical bytes
with median 294,092,800. Each scenario pays one extra allocation. The model permits
implementation. It makes no prediction for other corpora or for wall time.

Check the mechanism on the same x1 corpus with a counter added to two *separate*
builds. Record `(n + INLINE).saturating_sub(out.len())` before the resize, the number
of Open calls and the number of extensions of at least 800 KiB. Use the same
three-pass consumer with Read and lending and the same byte checks. Report all three
passes of a single invocation per API and variant. No elapsed-time comparison of
these instrumented builds. This measures the logical quantity under one schedule.
The clean paired wall experiment remains decisive for the registered next step.

## Reproduce

Use the same clean source tree and per-process baseline settings as the main experiment.
Each collection requires a new output directory. Pass the verified single Wikidata file
as `$input`. The counter builds require new private `counts-*` directories within
`target/pool-reuse`. In a counter triple, entries give Open attempts, length-extension
bytes and extensions of at least 800 KiB, in that order.

```sh
d=research/composition-probes/pool-ideal-delivery/reuse
python3 "$d/test_paid.py"
python3 "$d/ledger.py" "$input" > target/ledger.json
cmp "$d/ledger.json" target/ledger.json
python3 "$d/stage.py"
python3 "$d/counts.py" "$input" > target/counts.json
python3 "$d/paid.py" target/paid --input "$input" > target/paid-score.json
python3 "$d/paid.py" target/paid
```

## Observations at 2069051d5205dc9ba0ddbb87418466b9a3486f52

Both builds matched all 132 stress comparisons and survived early drops. The 32 fresh
processes completed both byte comparisons to libbzip2. The [raw rows](results/paid/raw.jsonl)
have SHA-256 `06a5a93fb3acc9eb8fc3aff9ee9a7b7845fc3bff482e5c48c3f4897487079a085`.
The [replayed score](results/paid-score.json) matches the original byte for byte.

| API | Size-aware / control wall, paired 95% | Peak RSS, median ratio | Control resize bytes | Size-aware resize bytes |
| --- | --- | --- | --- | --- |
| Read | 1.264 [0.883, 1.808] | 0.991 | 97,202,526 | 8,110,544 |
| Lending | 0.937 [0.522, 1.682] | 0.989 | 99,901,197 | 6,310,807 |

The byte columns are medians of the three passes of the separate
[counter builds](results/counts.json). Every pass took 233 Open constructions.
The first counter build failed at Cargo manifest discovery because a sparse checkout
omitted root examples, benches and tests. Including those directories at the same
source pin corrected setup before any counter data were taken. This failure did not
touch the paired builds or repeat the timed experiment.

The mechanism worked in this cell. Across the two APIs it cut large extensions from
658 to 45 across six passes. Changing which initialized outputs circulate also changes
cache locality and can withhold a buffer at the moment a worker needs one. Each effect
is charged in the paid test. The shared VM did not resolve a wall benefit for either API.
No physical comparison recommended by this registration. One further direction is to
keep the most recent buffer independent of logical length and reduce the emission
consumer's own temporary traffic. The byte savings cannot be added to a timing gain.
