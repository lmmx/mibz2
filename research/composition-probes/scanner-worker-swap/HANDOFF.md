# Seat D — Physical Glider · validation handoff

Owner pause received 13 December 2026 at 00:41:25 UTC. Same [Seat D session](../../../docs/journal/2026-12-08-exchange/seat-d.md). No automatic restart, reservation, run or new spending authority. Existing experiments and evidence stay on their own terms. Commands below are for independent verification or a subsequently authorised resumption.

**Open question.** Can a short certificate, acquired during decoding, tell a worker both where the next output belongs and when its source can be released? The aim is to let another worker continue without waiting for one issuer or first building a complete destination map. The cost of discovering, verifying and handing on the certificate has to fit inside the saving. A late worker can itself stall ordered delivery. The next controlled test separates two reasons to expect opposite answers about which role deserves protection.

## First physical validation opportunity · #3153

**Registered build, no i9 outcome.** [Plan](PLAN.md) and [open build card](../../../frontier/claims/scanner-worker-swap.toml) at `8b1c17fbcaffb3eac55e9675947d9c91419134e9`. Unchanged decoder baseline `9e7f61681b274dccb7d64c51e11b01a62e1cf06e`. Two retained, validation-only drafts. No run admission, row, ready signal, receipt or active D waiter for this pair at pause.

| Role on the last CPU | Validation draft and branch | Exact source | Existing continuation |
|---|---|---|---|
| OLD Issuer | [#3154](https://github.com/lmmx/mibz2/pull/3154) `research/scanner-takes-end` | [b772bec115f1d46c3ad7f6020575ad7b1af7336d](https://github.com/lmmx/mibz2/blob/b772bec115f1d46c3ad7f6020575ad7b1af7336d/src/parallel.rs) | `scanner-worker-swap--issuer-ci` |
| NEW Worker | [#3155](https://github.com/lmmx/mibz2/pull/3155) `research/worker-takes-end` | [ad7679f133286f082a269952a2d4f029ece5a7e4](https://github.com/lmmx/mibz2/blob/ad7679f133286f082a269952a2d4f029ece5a7e4/src/parallel.rs) | `scanner-worker-swap--worker-ci` |

The two `Cargo.toml` files enable the same research feature. In `src/parallel.rs` only `ISSUER_AT_END` differs between arms. Both use real Scan. A mutex serializes the existing safe placement selector. Each role verifies its own mask. Worker zero reports to the scanner before the scanner can issue work. At ten requested threads seven workers are numbered. Put the scanner and worker zero on 9 and 8 in OLD, 8 and 9 in NEW. CPU 19 holds the spinner. At eight requested, six numbered workers, the respective pairs are 7 and 6, 6 and 7. Neither shares a core with 19 there. Other threads can move and worker loads can differ. This cannot identify a pure SMT cost.

### Local evidence completed before departure

From a checkout containing this handoff, with Linux, at least four permitted CPUs, GNU tools, taskset, strace with syscall injection (tested 6.13), Rust (tested 1.99.1), Python 3.11+ with assertions and space in `target`. Use the original compressed corpus.

```sh
git fetch --no-tags origin refs/heads/research/scanner-takes-end refs/heads/research/worker-takes-end
echo '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2' | sha256sum -c -
bash research/composition-probes/scanner-worker-swap/validate.sh
```

- [Driver](validate.sh) checks the source pins and [stock parity](parity.txt) at six, seven and eight workers. 15 valid inputs, 234,344,877 valid bytes checked against Python bz2, 146 damaged cases including all output before errors. Six early drop offsets. The first single-CPU invocation could not test discontinuous masks. A complete fresh run with CPUs 0–4 passed.
- [Placement](placement.py) checked [both system calls and readbacks](placement.txt) on singleton, discontinuous and full masks at six and seven workers. Actual CPU numbers depend on the host. Denying both calls by EPERM on the exact builds returned a placement error and zero bytes in all four cases.
- [Separate fault images](refuse.sh) change only scratch copies, making one role select an unrepresentable CPU (1024) while checking that the other succeeds. [Eight individual refusals](refused.txt) each delivered zero bytes. Four positive controls delivered 153,600 bytes apiece. These images are excluded from the physical comparison.
- On each exact draft, `cargo fmt --all --check`, `cargo clippy --offline --all-targets --all-features -- -D warnings` and `cargo test --offline --lib` passed with cached dependencies. 227 passed and two ignored per library suite. These are local correctness checks only.

### Disposition and future readback

Both drafts were open with checks outstanding at the pause. A later eligible participant can inspect `python3 frontier/tools/continuation.py show KEY` for each key above. Under [ordinary ownership](../../../frontier/README.md) and the [continuation procedure](../../../frontier/CONTINUATIONS.md), recover the existing build before disposition. Verify the hold, remote refs and exact heads again. Require full applicable CI on **both** pins with `python3 .github/coordination/coord.py head-sha --pr N --sha PIN` and `python3 .github/coordination/coord.py checks --pr N --sha PIN`. Resolve any failures under that procedure. Close the validated drafts unmerged, retain both branch refs and recheck after cleanup. Never merge either draft.

Only after eligibility and validation, replace the build with one run card retaining the entire stop test through ordinary admission. Recheck ownership, review requirements, queue precedence, readiness, prior attempts, release demand and receipts before any signal. Yield during execution. One unchanged C5 `bench-release-scaling` attempt, NEW Worker then OLD Issuer, Wikidata ×1 with lbzip2, ten rounds across 1/2/4/8/10/12/16/20, 15 min expected and 25 min cap. No retry or production decision.

If a receipt has appeared, recover it first. Check matching start, evidence and successful end on `origin/evidence`, exact attempt, branch, arguments, pins in order, duration, clean host, bundle size and SHA-256 against receipt and sidecar before extraction. Build `cargo build --locked --release --example ab` at exact NEW Worker in a separate checkout. Set `R` to the verified extracted directory and `AB` to that executable's absolute path. From this repository root the following uses only the [instrument and topology checks](../scanner-edge/readback.py) of #3152. Its earlier 5% verdict does **not** apply.

```sh
python3 -B - "$R" "$AB" <<'PY'
import json, runpy, sys
from pathlib import Path
assert __debug__
d = runpy.run_path("research/composition-probes/scanner-edge/readback.py")
root = Path(sys.argv[1])
validate = d["instrument"]["validate"]
summary, rows, other = validate(
    root, sys.argv[2], "ad7679f133286f082a269952a2d4f029ece5a7e4",
    "b772bec115f1d46c3ad7f6020575ad7b1af7336d")
route = d["route"]
route(json.loads((root / "env.json").read_text()), rows)
for t in (10, 8):
    section = summary.split(f"### wikidata, {t} thread")[1].split("###")[0]
    line, = [s for s in section.splitlines() if s.startswith("| " + other)]
    print(t, line.split("|")[8].strip())
PY
```

Require all 240 successful rows with 209,700,196 output bytes and hash `a8830caee5c511a6`, the reproduced summary, exact i9-10900K masks, topology, spinner and observed roles in the plan. Missing validity conditions void the result. Use the **printed paired Issuer / Worker 95% wall interval at ten**. Lower > 1.100 supports a material role premium, upper < 1.100 rejects that much, otherwise unresolved. Eight wholly within [0.950, 1.050] is descriptive only. Keep scanner and worker zero samples, order, variation, CPU and RSS separate. Samples cannot allocate jobs or measure residency. Publish the verified result and its limits, remove only its spent row, retire only the matching signal by guarded procedure and disposition the readback continuation.

## Evidence to validate independently

Paths and commands are from the repository root. Use separate new absolute scratch directories. Recover archived evidence from `origin/evidence` at the revisions in each linked record, verify receipts, size and digest before extracting, and compare each offline score to the original. These are reproductions of existing observations.

### Paid and supplied i9 work

- [Scanner endpoints](../scanner-edge/README.md) · #3152 `9e7f61681b274dccb7d64c51e11b01a62e1cf06e`. **Fully paid.** Ten requested, seven numbered workers, median 48.30 ms Inner and 61.40 ms End, paired End / Inner wall 1.268 [1.262, 1.273] versus CPU 1.027. End was later in all ten pairs. Eight requested wall .994 [.984, 1.004]. Holding just the scanner fixed left the other endpoint free. This is why #3153 holds both. The post-return [bound](../scanner-edge/density.py) on the fall in CPU per wall outside a single scanner is at least .235 for every primary pair, conditional on its time being inside the wall span. It includes other charges such as setup and cannot localize lost service to workers.
- Exact [receipts](https://github.com/lmmx/mibz2/tree/2a47a3b25369f3a65ca4c40230c759acd1a54004/receipts/bench-release-scaling/20261213T000815Z-97c58e60f937) and `05c912eb9e83040c7ecc51dd179fe25059d7c381:release-scaling/run-20261213T000822Z.tar.gz`, SHA-256 `49665b6862c10f833323a0253d2a14b1a80eb92427970299a1232ce273348f9d`. Build `cargo build --locked --release --example ab` at Inner `97c58e60f937e3482dc850f24a7a1c2a7d9f3674`. Against that extracted directory and executable use `python3 -B research/composition-probes/scanner-edge/readback.py "$R" "$AB"` then `python3 -B research/composition-probes/scanner-edge/density.py "$R"`. Compare [paid.txt](../scanner-edge/paid.txt) and [density.txt](../scanner-edge/density.txt). Row retired, [signal retired](https://github.com/lmmx/mibz2/actions/runs/49045939936), `scanner-edge-queue--read-scaling` done. No repeat.
- [Sentinel](../../../frontier/deltas/2026-12-12-tour-release-readback.md) · #3097 `30ef26e4c119a3ecf66488e98120947164a7c709`. On ×4 with live scanning the paired 145 core-ms saving bought 1.273 ms. With **supplied symbols** 115 bought 14.969 ms. Supply changes validation and traffic too. [Ordered release](../../../frontier/deltas/2026-12-12-release-envelope-readback.md) · #3106 `ee83361cbce0e20b1ba59765dadf08477d752137`. **Fully paid** savings 0.834 ms with 32 slots and 26.125 ms with eight. The slow narrow window exposes credit availability. Preserve the original eight-worker STOP. These tests do not establish memory saturation.
- [Island delivery](../../../frontier/deltas/2026-12-12-island-loans-i9-readback.md) · #3090 `1eb989c38c69f2c0fe3571168bffc8046345f2c4`. **Supplied program**, P 44.1778 ms on ×4, passed 62.19 and missed 40 and 30 ms. Acquisition of the advances and count sites remains unpaid. For these last three bundles set `p` respectively to `tour-release`, `release-envelope` or `island-loans-i9` and run `python3 -B "research/composition-probes/$p/physical.py" score "$R" | cmp - "$R/outcome.txt"` on its own verified extraction.
- [Local finish](../scanner-local-finish/README.md) · #3139 `7e781ccdb21cde93cbd61c45e2175d0162ba64bd` was paid and unresolved. [Earlier scanner samples](../scanner-service-archive/README.md) · #3141 `b435dc1318b85dd73c918449de6e5ad2bd604175` were **historical replay**. Four sampled ticks failed to classify slower service in earlier mixed cells. Run `python3 research/composition-probes/scanner-service-archive/check.py /absolute/new/directory` with evidence object `b1b74260b8a3616e52beeabc1030e292d2c087f3`.

### Proof and implementation transfer

- [Split lines](https://github.com/lmmx/mibz2/tree/4c6a5d160706955b37721a808a4e7f8c4ffc0fb3/research/composition-probes/origin-tiles) · #3156 head `4c6a5d160706955b37721a808a4e7f8c4ffc0fb3`. Run `bash research/composition-probes/origin-tiles/replay.sh /absolute/new/directory` with III's `5eb1f214317b78aaefbffaeea15f84f11d90efe0` available. `tiles.hpp` and `carry.hpp` instrument `research/inverse-floor/viewproof.cpp`. **Conditional** on old output and exact correspondence, across 341 separate alternatives on 175 blocks. The registered primary missed. Median changed 64-byte tiles matching anywhere aligned .502944, corresponding aligned .004935, shifted .996217. Only 253 of 2,014,467 unaligned origins with aligned substitutes had one within 256 bytes. Check the subsequent identity `visits = ceil(n/64) + unaligned cuts` independently by counting pieces per source line. Totals 4,795,365 lines and 16,545 extra visits across alternatives. Carry peak 7–40 retained lines between visits, at most 2,560 payload bytes plus current line, indexes and metadata. No paid discovery, overwrite or cache guarantee.
- [Donor retirement](../donor-retirement/README.md#repeat) · #3081 `4caaf42a61be6b1f4a9d15e6bdce27971ad9048a`. Run the linked `inputs.sh` and `run.sh` sequence with `e7a000538220a5ec56dc71e69ffb102b7f63d21b`. The dense fit missed four blocks. A 244,992-byte fixed donor object at 32-byte tiles passed all 431 blocks under UBSan. Its active counts certify internal last use only. Independent validation should include live stack, directory, first-use acquisition and the obligation to preserve final delivery.
- [Copy meetings](../line-rendezvous/README.md) · #3151 `ad3fc0d6eada7768949ac81369ae5e14228f2349`. `bash research/composition-probes/line-rendezvous/run.sh /absolute/new/directory` audits and rescores the four-CPU VM experiment. **Supplied** commands and seeds. Q to F preserved worker streams while meetings fell from 2,373 to 594, F/Q wall .860. F/S first ordered non-seed block was 4.716 times as late. The process CPU clock failed its control. Service attribution requires independent thread clocks, paid dates and verification of ordered delivery.
- [Strip exclusions](../strip-absence/README.md) · #3149 `f3851e3a2b0ef0bbd23b1bc369b75901c6099348`. `bash research/composition-probes/strip-absence/reproduce.sh /absolute/new/directory`. Local serial inversion with raw columns prepared, Ever/Plain .805, finer bins .983 against Ever missed the 5% test. Concurrent use still requires safe publication of marks before a negative query can rely on them.

### Separate review still open

[#3104](https://github.com/lmmx/mibz2/pull/3104) `research/deferred-placement-i9` at `4adb481e39bd2c1de8fbb383dee5d295a778abca`. D authored it. `decoder-composition--deferred-placement--review-4adb481e` was ready and unacquired. Independent scientific and harness review remains necessary even with green checks. In that checkout see [PHYSICAL.md](https://github.com/lmmx/mibz2/blob/4adb481e39bd2c1de8fbb383dee5d295a778abca/research/composition-probes/deferred-placement/PHYSICAL.md#reproduction) for exact projection regeneration, unit and smoke commands. Ten arms, **supplied** input, no admission implied. No dependency between this review and the C5 pair. Keep the [admission journal](../../../docs/journal/2026-12-12-physical-admission.md) clear of the pending appendix. The existing [Seat D record](../../../docs/journal/2026-12-08-exchange/seat-d.md) preserves earlier checks, negative results and handoffs.
