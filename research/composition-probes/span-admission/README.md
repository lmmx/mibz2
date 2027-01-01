# Bounded scratch for runs of short spans

Branch-only candidate B at b6e1733f8505860c775bfa73a3b70f9422848e51.
A at 2d115ea53b9035d9ac089b92d7780d069eb27fb2 failed the VM screen.
Its plan retired-A.json is historical only. Reproduce A's tooling at 98e26fb91.
Diff its src/ against 3eaa17ed17aa89d7811fdbe40ef11064ca636e23 to isolate the
admission change. See FORECAST.md at 88095dc00 and FORECAST-B.md at 98e26fb91. #4233 stays LOSS. The old
evidence, scorer, release state, model investigation and queue are untouched.

## Bound and progress

The index already knows a conservative compressed length hint for each job.
Within each indexed segment, partition the spans into runs at the existing
front-end cutoff of 4096 bits. Four or more consecutive spans below that
cutoff qualify for narrower admission. A gave them four owners and six
positions. B uses the BZh level hint on each qualified job. Divide 18 by
level, round down and clamp to 2–4. Thus levels 7–9 get two owners,
5–6 get three, 1–4 get four, each counting the caller as owner zero.
Claiming also requires distance below owners + 2 from the delivery head.
For an entirely limited index at EOF, cap actual spawns at the maximum
required width minus one. For other jobs the caller now declines a
speculative steal with 900,000 or more ready bytes behind a claimed head.
This leaves it available to drain output. Narrow jobs still have the
original 6 MiB caller limit plus their own admission window. There is no input name,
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
  Use the pinned v0.5.42 comparator d7bb847493d5968cefe5a9c166fd4d39fd197601.
  A used vm.py HOME vm.jsonl. B uses screen-b.sh with HOME set to the
  parent of the repository, build logs in vm/stock-{D,J}.txt and
  vm-b/cand-{D,J}.txt, and a fresh output directory for measurements.
  To analyze existing data use python3 -B with vm.py or vm_b.py on the
  corresponding paired.jsonl, then gates.py on that same file. Average
  paired log ratios across layouts within round, then use a two-sided
  t interval over the six (A) or twelve (B) round estimates. Negative rounds are diagnostics only. The only
  harness edit is the identical optional Machine::of on the calling thread,
  outside timing. No forced machine belongs in the physical experiment.
* For B run check-b.sh HOME/cand-D. It runs boundaries.sh at six levels,
  then check.sh and seeds 72 and 73. check.sh HOME/cand-D uses #4233's differential source, linked here to the
  candidate and the root lock's bzip2 crate for fixture generation. It compares
  against parallel_with (three workers, 12 slots), checks bytes and error
  details and counts separately any prefix-compatible source-failure differences.
* Run probe.sh EMPTY_DIR, then sweep.py EMPTY_DIR sweep.jsonl. Both Python
  drivers also accept just their JSONL file to regenerate the table.
  The sweep at A isolates the unchanged block function. It bypasses both
  admission rules. The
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
guard decisions. The scorer only substitutes the recipe name. Retired A passed smoke
at digest ead0be2f6960ef4b31ff8f08225830dae360977da4b52ce28122839de64b82f4.
No physical run has been requested. The separate upigz qualification was
first (lmmx/upigz f581972aa1fb8c1d33f657c8923ade52dc36a888).
Independent context acquired after design freeze, upstream ba2d6e67a (#4241),
measured sensitivity to competing writes on a different VM. This investigation
does not adopt its Open route or change the critical-path study.
