# Withdrawn before dispatch, 24 December 2026

**Do not queue this comparison.** [Independent review 6496139119](https://github.com/lmmx/mibz2/pull/4012#pullrequestreview-6496139119)
found that the old producer loses on short blocks. The registered grid
does not cover them. The [separate reader check](../SMALL_RESULTS.md)
examines that loss and the upstream change. The registration below was
written after the initial VM data. It was an exploratory transfer question
under PERFORMANCE-POLICY 2b and 2c. It never ran on the workstation.

The frozen plan and its source files remain here for inspection. The
proposed run card and live recipe were withdrawn. The original paths,
including the validator target and JSON in `bench/cooperative`, apply
only in [this historical checkout](https://github.com/lmmx/mibz2/tree/c8bd00716593b4423280679c370d9312f7e97811/research/composition-probes/seq-rank-settle/i9).
Use that revision for any offline reproduction of the preflight.
This directory cannot dispatch a run.

Before another request, check #3940's physical outcome and the accepted
source, with then-current stock as the baseline. Preregister a new VM
comparison there with both level 1 and level 2, and carry those cases
into any physical grid. Justify each guard causally, explain why cheaper
evidence cannot answer the question, and set out what changes with each
outcome if proposing more than 30 minutes (PERFORMANCE-POLICY 4a).
The budget and instructions below do not carry over. Any new candidate
needs its own ordinary review, exact-pin validation and queue authority.

---

# Does the sequential reader gain transfer to one physical core?

Target-transfer registration for the i9-10900K, under
[the ordinary cooperative rules](../../../../bench/cooperative/LIFECYCLE.md).
[Machine-readable plan, archived verbatim](frozen.json).
No physical measurement, queue entry, release decision or adoption authority
is implied by checking in this registration.

## Reason to spend one comparison

The [complete VM comparison](../RESULTS.md) against stock gains 8.6 / 8.4%
on x1 including read delivery. The distinct medians gain 7.2 / 5.6%, with
one interval spanning a tie. The aligned pattern median missed a local
guard by 0.063 percentage points. The [same-producer control](../MARGINAL.md)
cannot resolve the marginal advantage of settlement in three of four cells.
That leaves a decision about **the whole reader**, including its rejection
paths and memory use. Under PERFORMANCE-POLICY sections 2b and 2c, preserve
the local miss and ask whether this exact combination merits a production
port. The operation specific to this probe is direct settlement into the
consumed reader block. No new timing of #3989's allocation exchanges,
#3994's plain decode, the pool, or the stream workers.

**Prediction before data.** x1 about 0.95 (0.92–1.01), distinct about
0.97 (0.94–1.02), in each layout. The earlier direct-route physical gain
of #3940 was smaller than its VM gain. The file and rolling hash below
also dilute the savings. Text may pay for a late refusal and pattern may
move with code placement. Expect both within 2% and other guards within
1.5%, peak within 5%. These are predictions, never prices used by the decoder.

## Sources and endpoint

* **Stock** is db20935fbd58a85f7134feb48366f389027abe8d, the measured
  master with #3628 and #3910. **Trial** is the lazy implementation
  generated from the scripts at 6c93dcc68ac1206793631b3987c0877320c3ee1f.
  That pin includes a fix for generating trees under `target/`. The
  resulting two `src/` trees, Cargo inputs, toolchain, `ab` and VM probe
  were compared byte for byte to the original VM sources. The proposed
  constructor is pinned independently to c92ce3b1f27f572753a54b6eeae244112be843b9
  (#3940), diff from db4638be15ee5cee4122905204b29fad7bcfbc4f. Only its
  specified front and Open dependencies enter the trial, as in the VM test.
  Reassess relevance if either proposal or production changes.
* [prepare.py](prepare.py) checks the source digests, the candidate files
  against Git and the pins in the overlay. It builds the original
  `examples/ab.rs` separately against each tree, Rust 1.99.1, locked,
  release, default and JCC-32B. [machine.py](../machine.py) checks the
  compiler, features and hot paths before runs. The four executable
  digests, disassembly summary, input digests and host facts are archived
  with each batch. The run pin is the actual reviewed head carrying this
  plan, its validator and its own validation row. It differs from the
  candidate source pin.
* Standard `ab` `mibz2`, one pinned thread, opening a file and calling
  `BzReader::new` through EOF. It allocates the normal 4 MiB drain buffer
  and hashes every delivered byte. This changes the boundary from the
  VM's 64 KiB buffer and preloaded input. The child clock includes the
  file, scanner, constructor, refusals, checks, delivery, hash updates and
  scratch disposal. Shell startup, corpus preparation and compilation are
  outside it. No kept decoder or destination. The label wrapper selects
  only a build and a file. It does not route blocks.
* Wikidata x1, 3,532-block distinct prefix and the six scale-16 guards.
  The [input manifest](../results/inputs.sha256) is common to the VM.
  The cooperative runner hashes x1 and the seven descriptors. The driver
  verifies the actual compressed bytes after generating the guards and
  cutting the checked prefix with the stock tree. Missing prefix chunks
  come from bench-data at 21f17ee6f953542e4b5af5fb3642739f47c90245.
  The dense start of that prefix is a stress case, not a dump-wide sample.

## Fixed decision and budget

Two batches of eight rounds, each with a separate warmup round. Four
executables rotate through all positions, then reverse. The two layouts
are scored separately. One batch contains 256 measured calls and 32 warmups.
The harness uses a 60 s settling check per batch, its 2 s busy gate and
100 ms prespin per run, and sysfs readings. No in-child hardware counters.
Require a complete grid, comparable host and build facts, positive resource
records and matching output hashes. No data-dependent sample removal.
One attempt, cumulative 2,700 s, batch ceiling 1,800 s. Preparation inside
the driver is charged to the budget. Release work has priority.

Use the median paired trial / stock `wall` ratio and a two-sided 95%
percentile bootstrap over rounds (10,000 draws, seed 2397). Report CPU,
peak RSS and medians in ms beside it. Apply the first matching rule.

1. **LOSS** if any x1 or distinct lower bound is above one. Stop this port.
2. **REVIEW COST** if any guard lower bound is above one with a point above
   1.015, or median peak ratio exceeds 1.05 in any cell. Inspect the cost
   against the actual standing envelope.
3. **TRANSFER** if x1 and distinct upper bounds are below one in both
   layouts. Consider production integration with the upstream constructor.
4. **UNCLEAR** otherwise. Preserve the evidence and weigh under the
   standing policy. No unchanged retry.

These outcomes guide follow-up only. Even TRANSFER cannot waive independent
B5 scrutiny, the producer decision, applicable production CI and physical
acceptance. The existing [contract](../CONTRACT.md) identifies what needs
review. Do not run in the exploratory lane or use a partial batch.

## Reproduction and custody

`just validate-bench-seq-rank-settle-i9` replays the VM scores, verifies
source and input descriptors, checks synthetic verdicts and failure cases,
builds both layouts, generates and checks the six guards from the finished
cache, disassembles and validates the actual `ab` invocations
without a timed run. The ordinary exact-pin workstation process requires
a live validation row in the candidate branch's own queue, successful
recipe validation at that head, independent review there, and an authorised
queue-only append on master. The research archive alone cannot be signalled.

After confirming the evidence receipt and SHA-256 of the final bundle, run
`python3 -B research/composition-probes/seq-rank-settle/i9/readback.py BUNDLE_DIR READY_PIN`
on the extracted directory, using the plan at that pin. Record the result,
including costs and missed predictions, with the investigation.

### Local preflight

On the same KVM host as the screen, the dry validator built and checked both
layouts. [The four ab disassemblies](../results/ab-machine.txt) are for this
preflight only. All seven generated inputs matched their compressed digests.
The launcher was exercised separately with `AB_SHA256=1` on the two input
path types. All four children agreed on each output. No timing from these
protocol checks enters the evidence.

| Input | Bytes delivered | SHA-256 |
|---|---:|---|
| x1 | 209,700,196 | `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf` |
| pattern | 78,400,000 | `ea290f5f35cdab015acfbff225c1022331d0aea0ec81eab48bba75e4f040af52` |

A temporary synthetic bundle exercised the reader end to end. It accepted
the complete grid and refused a different pin, a different plan, a damaged
batch, mismatched output hashes and different executable facts across batches.
No synthetic observation is saved as a measurement.

### Cache correction before dispatch

The first full cold preparation after the dry build exposed a move of the
temporary cache. The stock `ab gen` starts Git in the absolute Cargo source
directory embedded at compile time. That directory had disappeared after
the move. A preparation check using the live, unmoved compiler tree had
succeeded. The build now uses its final directory throughout, records that
directory on completion and rejects an incomplete or relocated cache. Dry
validation regenerates the guards using the published build. The compressed
digests, code under test, scoring rules and budget are unchanged. This
correction precedes any workstation request.
