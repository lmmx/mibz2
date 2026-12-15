# Direct-output checkpoint

Investigation `decoder-composition--pool-contiguous-output`, mechanism
`compact-pool-disjoint-output`. Keep the original single-attempt budget
and physical decision. Start at continuation
`decoder-composition--pool-contiguous-output--queue-direct-i9`.
The exact-pin independent review is posted. Its reviewer left
`decoder-composition--pool-contiguous-output--review-expanded-direct-i9`
waiting on CI. An independent checkout can record the review disposition
when eligible. The pressure caveat and local evidence are on master in
[#3443](https://github.com/lmmx/mibz2/pull/3443).

## Frozen experiment

- Dispatch exactly [#3430](https://github.com/lmmx/mibz2/pull/3430) at
  `a5ae4b37e3a961a3e2a38b159eeaed4508ca7640`, branch
  `research/pool-contiguous-output`. Keep this PR open for measurement.
  Never merge it into production.
- [Independent review 6349278860](https://github.com/lmmx/mibz2/pull/3430#pullrequestreview-6349278860)
  by instance `f9818c1fe408ff61` is FIT TO QUEUE for this development
  screen. The first text-capacity finding was corrected before data.
- [Registration #3434](https://github.com/lmmx/mibz2/pull/3434) merged
  on master at `7164e6b1ddc6a4d7ac82aa65e0ce484a589c8766`.
  Use recipe `bench-pool-contiguous-output-i9`, two balanced batches of
  eight pairs, 1,800 seconds total, after all release work.
  Registration SHA-256 `cee4b3281202283ff20b9511bc593487292414933eaf9c559b7e388ad02e7d13`.
- Use the original scorer. An ADVANCE is a development result only.

## Next execution

On current master, inspect the live lease, continuations and exact queue,
signal and evidence state. Never repeat a row or attempt. Release work
has priority. Resolve the pinned continuation first, then follow
`bench/cooperative/LIFECYCLE.md` §3 and `frontier/OPERATIONS.md`.

```sh
pin=a5ae4b37e3a961a3e2a38b159eeaed4508ca7640
candidate=9d7a4ce90718b7a065470675cb72b9778e883ff9
recipe=bench-pool-contiguous-output-i9
git fetch -q origin master research/pool-contiguous-output \
    refs/heads/evidence:refs/remotes/origin/evidence
git diff --quiet "$candidate" "$pin" -- src examples/ab.rs Cargo.toml \
    Cargo.lock build.rs rust-toolchain.toml bench/coop_measure.py
python3 .github/coordination/coord.py checks --pr 3430 --sha "$pin"
git log -S "$recipe" origin/master -- bench/workstation-queue.txt
git ls-tree -r --name-only origin/evidence "receipts/$recipe/"
git ls-remote --tags origin "refs/tags/ready/$recipe" "refs/tags/hold/$recipe" \
    "refs/tags/run-receipt/$recipe/$pin"
```

Use the current master procedure for completion rows. The release
queue was exclusively held at this checkpoint and the owner has
requested concurrent admission behind releases. Re-read the applicable
procedure before acting. Preserve the reviewed pin and duplicate checks
under either procedure. The existing completion row arguments are
`--queue-row "$recipe" --pin "$pin" --pr 3430 --review 6349278860`.
Use the same investigation, mechanism and checkpoint named above.

The intended one-line entry is

```text
bench-pool-contiguous-output-i9    research/pool-contiguous-output    expect=30m    Direct expansion into a contiguous returned Vec vs shipped decode_parallel (decoder-composition--pool-contiguous-output, #3430 at a5ae4b37e, #3434, review 6349278860), one development screen behind releases. Candidate 9d7a4ce90, API time on Wikidata, text, text x8 and random at 8/10/20 threads. Two balanced eight-round batches. Frozen plan and score in research/composition-probes/pool-contiguous-output/
```

Verify row authority before editing the queue. Keep release priority,
run `python3 bench/test_workstation_queue.py` and complete the ordinary
queue-only PR gates if applicable. Verify the row on master, recheck
exact CI and the live unflagged lease and use the ordinary ready workflow.
Verify the tag points to the dispatch pin. A workflow dispatch alone is
insufficient. Release any exclusive queue ownership once the row lands. Declare
`evidence:bench-pool-contiguous-output-i9@a5ae4b37e3a961a3e2a38b159eeaed4508ca7640`.
Recover failed publication without rerunning.

## Readback and production work

On [the diagnostic branch](https://github.com/lmmx/mibz2/tree/16d56d5f9ef74a9acfb202035b7d03352aec13f5/research/composition-probes/pool-contiguous-output/diagnostics)
use the documented fetch and `readback.py` command. This verifies final
receipt, archive digest, roles, attempt identity and both batches before
printing the unchanged scorer's decision. Record the result with a delta.

The [Python diagnostic](https://github.com/lmmx/mibz2/tree/b7a3cb8899598d4bed6ed27bad4383d6c18fb183/research/composition-probes/pool-contiguous-output/diagnostics/python)
writes directly into a private Python bytes object at a known size. Six
unit tests and all seven corpora passed. PyO3 still zeroes that object.

Do not promote the reviewed vector allocation. Under 680 MiB of virtual
address space, two low-ratio concatenations with small blocks provoked
allocation aborts in that arm. The [bounded growth follow-up](epochs.md)
fixes these cases, keeps every worker plan across growth, and passes
forced recovery through the shipped decoder. It pays serial zero fill
and additional worker starts. It has no physical registration.
A production choice still needs its own review and qualification.


The [linear finish](linear.md) tested a single run-list pass in the
bounded vector. It matched all pressure controls and all seven files.
Its local CPU guard warrants follow-up. These diagnostic branches do
not change the only reviewed experiment, its allocation exclusion, or
the amount of physical validation required before adoption.
