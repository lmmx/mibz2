# explore--coop-workers-knee

**Question (frozen 2026-12-03, before data):** on the i9-10900K (10 cores, 20 hardware threads), each plan with the window the default would give it, do teams of two beat one worker per thread at 10 threads, one thread a physical core? Does the sign of that gap survive at 20 threads, where SMT siblings share cores?

**What the arms build on this host:** both arms are explicit plans (`examples/ab.rs`, `BzReader::parallel_planned`). They bypass `Plan::for_threads` and the default's i9 trimming, and each keeps `SLOTS_PER_THREAD` (4) blocks a decoding unit (a worker or a team), the window `StreamDecoder::new` would give that plan.

| threads | `mibz2-workers-w` | `mibz2-team2` |
|---|---|---|
| 10 | `Workers(10)`, 40 slots | `Teams { 5, 2 }`, 20 slots |
| 20 | `Workers(20)`, 80 slots | `Teams { 10, 2 }`, 40 slots |

Each cell therefore contrasts two plans as the default would run them, each with its own kernel and its own window, at the same thread count. A gap is attributed to the plan as run, not to the plan apart from its window.

**Registration:** `bench/cooperative/bench-coop-workers-knee.json`. It is schema 2 with purpose `mechanism`, and its contents are:
- one balanced batch of 4 global rounds, with arms `mibz2-workers-w` and `mibz2-team2` at 10 and 20 threads;
- `batch_seconds` and `budget_seconds` both 600, with an investigation ceiling of 1800 s;
- a harness built at the dispatched pin.

`roles.candidate` (`c8dd780`) names the decoder source. Dispatch only at a pin where `git diff --quiet c8dd780 <pin> -- src Cargo.toml Cargo.lock` holds.

**Decision rule:** mechanism only, with no adoption consequence. A cell's gap counts only when its paired ratios across the 4 rounds share a sign.
- A counted gap of the same sign at 10 and 20 threads: the ordering of the two plans does not depend on SMT sharing.
- A counted gap at 10 that vanishes or changes sign at 20: the ordering depends on SMT sharing.
- No counted gap at 10 threads: no finding beyond "unresolved at this sample", which is recorded as such.

The reading is recorded here as a finding (`findings.tsv`), citing the attempt's receipts. The raw timings are not a finding. The finding concerns these explicit plans only, not the default policy, which builds neither of them on this host.

**Role in the migration:** this is the shorter experiment of the acceptance demonstration (`bench/cooperative/LIFECYCLE.md` §9), and the comparison yields to it.

## Record (append-only)
- 2026-12-03: registered and frozen. Not yet run.
- 2026-12-03: question and arm description revised before any data or ready tag, after independent review found the first wording misdescribed what the arms build on the i9 (#2473). The text above is the frozen version.
- 2026-12-03: ready tag set at 2fceb669 and queued (#2476). Not yet run. Next: read back through `evidence:bench-coop-workers-knee@2fceb669` once the workstation has run it.
- 2026-12-03: **run and read back.** Attempt `bench-coop-workers-knee/20261203T200216Z-2fceb6690fcb` at 2fceb669 ran as one batch between the comparison's batch 0 and its resumption. Final evidence `327ff247` (bundle sha256 `7b9c18e5…`, checked), read through `evidence:bench-coop-workers-knee@2fceb669` (continuation `cooperative-rd-lifecycle--read-knee`). `verify_grid` accepts: 16 cells, one output hash, every run a success, effort 13.0 s. Paired `workers-w/team2` wall ratios: at 10 threads 0.347 [0.320, 0.376], 0.335 to 0.374, and at 20 threads 0.207 [0.199, 0.214], 0.200 to 0.212, every round one sign at both. **By the frozen rule:** a counted gap of the same sign at 10 and 20 threads, so the ordering of these two plans does not depend on SMT sharing. Its magnitude does depend on it. The finding is in `findings.tsv`, citing the receipts.
