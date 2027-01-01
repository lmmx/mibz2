# Bounded scratch for runs of short spans

Branch-only candidate 2d115ea53b9035d9ac089b92d7780d069eb27fb2.
Diff its src/ against 3eaa17ed17aa89d7811fdbe40ef11064ca636e23 to isolate the
admission change. See FORECAST.md at 88095dc00. #4233 stays LOSS. The old
evidence, scorer, release state, model investigation and queue are untouched.

## Bound and progress

The index already knows a conservative compressed length hint for each job.
Within each indexed segment, partition the spans into runs at the existing
front-end cutoff of 4096 bits. Four or more consecutive spans below that
cutoff can occupy only owners 0–3 (caller plus up to three fixed workers).
Claiming such a span also requires distance below six from the delivery head.
For a complete limited index, cap actual spawns. There is no input name,
signature, total length or processor identity test. No wait for a future chunk.
Small fragments interleaved with long spans stay eligible. A short run split
at a seam can escape limiting and short compressed spans can be tiny decoded
blocks. Neither hint can certify content. Other jobs still have the original
global bounds and can retain their own scratch. This is not a global RSS cap.

The caller retains its unconditional claim of an open head. A claimed head
has an owner performing the ordinary finite decode, never waiting on an
admission token. Retirement wakes sleeping workers. With mixed spans the
first wider claim can wait until the next delivery wake, a possible utilisation
cost. No token can be leaked on errors, discarded false markers or unwind.
Segment retention, ordered repair, CRC, reader failure and cancellation are
unchanged. The exact same limitations on delivery before source failure as in
#4233 apply. There are no new unsafe operations in the rescue.

## Reproduction

From repository root, p=research/composition-probes/span-admission. Build the
canonical corpus with bench/corpus.sh (windows from origin/bench-data, see
bench/wikidata.json). Run inputs.py's files() to check the original input
digests and materialize x4. The generated long-pattern bytes are copied
verbatim from 3296d63a88043ac4aedf594cb8c2106e698264b1. archive.py uses
the committed stock i9 comparisons from 31 December, with a different 19.6 MB
periodic input. It reports medians and peak RSS across rounds. Stock stream
dispatch changes with thread budget, so this is context for the mechanism.

* Run build.sh DEST PIN D or J separately for stock and candidate, with
  destinations HOME/{stock,cand}-{D,J}, locked release, rustc 1.99.1.
  vm.py HOME vm.jsonl produces the raw rows and table. Paired log ratios
  averaged within each round across layouts, then a two-sided t interval on
  the six round estimates. Negative rounds are diagnostics only. The only
  harness edit is the identical optional Machine::of on the calling thread,
  outside timing. No forced machine belongs in the physical experiment.
* check.sh HOME/cand-D uses #4233's differential source, linked here to the
  candidate and the root lock's bzip2 crate for fixture generation. It compares
  against parallel_with (three workers, 12 slots), checks bytes and error
  details and counts separately any prefix-compatible source-failure differences.
* Run probe.sh EMPTY_DIR, then sweep.py EMPTY_DIR sweep.jsonl. Both Python
  drivers also accept just their JSONL file to regenerate the table. The
  temporary probe links stats_alloc 0.1.10 (crate digest
  5c0e04424e733e69714ca1bbb9204c1a57f09f5493439520f9f68c132ad25eec).
  No instrumentation in any comparison binary.

## Independent review requested before registration

Review the entire candidate against d7bb847493d5968cefe5a9c166fd4d39fd197601,
the admission delta against #4233, the raw VM evidence and the prospective
comparison in review-copy.json. In particular check worker and caller progress,
mixed streams and short tails, machine dispatch, every guard, pin and budget.
Report material objections, and give an explicit verdict on registration.
A favourable pre-registration review does not substitute for the exact-head
review and CI of any subsequent registration. No authority to merge or release.

The review copy lives outside bench/cooperative. Run python3 -B
research/composition-probes/span-admission/draft.py to regenerate it and test
the plan, source digests, identities, synthetic grid, invalid evidence and
guard decisions. The scorer only substitutes the recipe name. Smoke passed
at digest ead0be2f6960ef4b31ff8f08225830dae360977da4b52ce28122839de64b82f4.
No physical run has been requested. The separate upigz qualification was
first (lmmx/upigz f581972aa1fb8c1d33f657c8923ade52dc36a888).
Independent context acquired after design freeze, upstream ba2d6e67a (#4241),
measured sensitivity to competing writes on a different VM. This investigation
does not adopt its Open route or change the critical-path study.
