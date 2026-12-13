# Independent foundations record

**Paused by the owner on 13 December 2026.** For the current state and validation instructions see README.md (SYNTHESIS.md in the stand-alone ZIP), record/234-pause.md and the last section here. No new work is pending from this session while paused. Earlier statements of plans, ongoing calculations and time windows are historical.

Started 12 December 2026. This directory contains working papers, unsimplified mathematics including false starts, experiments and measurements. See record/125-resume.md for the first checkpoint after the owner's second instruction. The record is ordered by **integer** section number. A failed conjecture often motivates the following result. A passage can be superseded later in the record. Dates are UTC. No performance target is claimed met by the results through §125.

* record/00-start.md gives the frozen reference, performance contract and reading notes. Read 90-granularity.md and 107-refutation.md on what is to be challenged.
* The proof of the packed reduction is in §§91–93 and relay/choices. The stronger time bound for explicit runs, §102, is in relay/timers. The first step in taking simultaneous execution seriously *inside* that proof is §§115–118. Sections 104–106 treat provenance and the two-sided forest.
* For the physical placement and information experiments, see §§108–114 and §§119–124. The reverse chronological entry points are relay/reader/README.md and relay/address/README.md. These studies include both code and controls. The former gives one intervention with a measured benefit on the same layout counts, the latter a paid VM comparison with work still slower than the production pool.
* For constructions avoiding a dense permutation see §§39–44, 53–57, 67–70, 71–79. For other attempts at changing the problem entirely, see rational transforms (§§1–5), anonymous state (§§80–84), and late information including two real pairs indistinguishable up to a near-final bit (§§97–100).
* Keep the results on actual *paid* experiments distinct from the many measurements of conditional oracles. In particular the single-core inverse experiments in §§65,79,89,96 and the four-CPU pool experiment §§111–113 are VM observations. The i9 contrasts are readings from the project. No i9 trials were commissioned by this inquiry. No use of repeated copies as free information.

## Layout

The relay directory carries the authorship-specific proof and reproduction bundles. The public versions are in [research/foundations](https://github.com/lmmx/mibz2/tree/6027beaa198439c2ff74b6ab9e0d75e192c9a00e/research/foundations) in lmmx/mibz2. The archive includes the aliases connection-halving for spectrum, connection-cores for cores and packed-inversion for packed. The working source tree uses the short names. Run the bundles with their included instructions. They are the recommended entry points. Paths in the intervention notes are relative to the public project. No reply or other researcher's time is required.

src contains the working apparatus. This includes intermediate versions, exploratory programs requiring other scripts, fitted probes and audits with different assumptions. These are independent executables. No blanket build of all tests is intended. The citation or corresponding record file identifies what was actually used. CSV, text and log files are in results. Some measurements were repeated later. Their file names refer to local experiments in this record, not the project queue. For matching a paper to its executable use the corresponding relay bundle first.

## Working tree for the pin

Use a private parent with sibling directories inquiry (this directory), reference (lmmx/mibz2 at b292a2add4cf6718ae054369fb510fead4fc6c84), data (same repo's bench-data at a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a), scratch (temporary artifacts). Compressed data, modified copies, proprietary tools, caches, binaries and Rust build directories are excluded. Use Linux, Python 3.11 or later, GCC with C++20 and a suitable Rust toolchain. I used Rust 1.90.0 with the baseline. Some scripts use NumPy and SciPy. From inquiry:

~~~sh
mkdir -p ../scratch
python3 src/corpus.py ../reference/bench/wikidata.json ../data ../scratch/wiki.bz2
sha256sum ../scratch/wiki.bz2
bzip2 -dc ../scratch/wiki.bz2 >../scratch/actual
sha256sum ../scratch/actual
cargo run --release --bin observation -- ../scratch/wiki.bz2 >../scratch/entropy
g++ -std=c++20 -O3 src/test_coissue.cpp -o ../scratch/issue_test
../scratch/issue_test >../scratch/checked_cells
cmp ../scratch/checked_cells results/test_coissue.txt
~~~

Input digest 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 and answer digest 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf. The entropy observer creates trusted little-endian block records. Block indices start at zero. Unless the text states otherwise, positional statements concern the 233 large blocks of one copy. The synthetic mathematical inputs need not be valid bzip2 files. Some of the larger dense audits require several gigabytes of storage or memory. Check assertions must be enabled.

The leading "$" in mathematical markup denotes mathematics, with shell examples in code blocks. SHA256SUMS in an exported archive covers all included files except itself. All instructions that mention a scratch path should be used only with a dedicated, disposable scratch directory.

## Second checkpoint, through §167

The first checkpoint covered §§0–125. Add the following to the reading path.

* §§126–138 and relay/parallel establish a simultaneous construction from packed entropy symbols or runs and show exactly where a queue method can cost much more than the computation. The executable includes a check on the pin.
* §§139–144,151–159 and relay/word apply an execution model of bounded word operations to the entropy grammar. Small machines can have qualitatively different powers. The experiments include every symbol on the pin. The apparatus with the better asymptotic result has high actual counts.
* §§145–150 and relay/placement cover the first family of fixed-CRC scaled valid files, and finite experiments in two-site communication. §§164–167 give the new stronger first-byte result. These constrain what claims are possible about cheaper forms of reading.
* §§160–163 and relay/occasion treat a different price for an observation at different sites in an actual program with concurrent producers, workers and readers. Exact optima and counterexamples. The inputs are traces from D's i9 readings. The additional experiment is replay only.
* Work in progress at this checkpoint concerns a machine whose **load addresses** inside a selector stretch are independent of all previous table responses. The aim is to expose the clock without having to spell yet. The unrecorded preliminary CSV quotient is generated by src/quotient.cpp with the pin as first argument and observations on stdin.

The public bundles up through [occasion](https://github.com/lmmx/mibz2/tree/47e92262b68c6748156fba7ddc1a503b3aad840e/research/foundations) have reproduction scripts or directions there. No new paid i9 claims. More recent sections will appear in a subsequent update.


## Third checkpoint, through §200

* §§168–171 (relay/tile), 172–175 (private failures), 176–187 (relay/cells) contain two ways of finding the complete Huffman clock on the real input, the one-position overlap proofs, and **matched paid controls** including a reversal on identical bytes. See each README and the records for what was claimed before observation.
* §§188–195 and relay/meaning, published [here](https://github.com/lmmx/mibz2/tree/7834ef75bcec6587a6e0fed4b657986936b7e17c/research/foundations/meaning), give exact prefix settlement, reuse of one physical address by several logical visits while reading the same spelling code, and the minimal FIFO. The reproduction script was run afresh on the prepared grant and matched all four full table hashes. There is no whole-decoder or chip result.
* §§196–199 are the next approach, with a static solution using the order on virtual addresses as a resource. All five powers tested by the unchanged reader on Linux shared views, with matched CPU controls on the square. See record/199-views.md. The earlier experiment on one bit in two views is III's CM14b. §200 starts a new formulation where one 32-bit load supplies both a link and up to three letters *without* even the rest of the line. At this checkpoint this is a hypothesis subject to a capacity test. See later records for developments.

To repeat §§197–199 first use relay/meaning/partial_prepare.sh. With the dedicated directory named SCRATCH below and reference answer from above, from inquiry

~~~sh
P="$SCRATCH/research/composition-probes/rank-issue-lead"
F="$SCRATCH/research/inverse-floor"
DATA="$SCRATCH/target/floor/reorder.bin"
for u in page_price page_direct window_test window_time
do
    g++ -std=c++20 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt -O3 -I"$P" -I"$F" "src/$u.cpp" -o "$SCRATCH/target/$u"
done
for u in page_price page_direct
do
    "$SCRATCH/target/$u" "$DATA" >"$SCRATCH/$u.txt"
done
"$SCRATCH/target/window_test" "$DATA" ../scratch/actual >"$SCRATCH/window_test.txt"
python3 -B src/window_stats.py "$SCRATCH"/{page_price,page_direct,window_test}.txt | diff - results/window_stats.txt
for i in 0 1
do
    taskset -c 2 "$SCRATCH/target/window_time" "$DATA" ../scratch/actual "$i" >"$SCRATCH/wtime$i.csv"
    python3 -B src/window_stats.py "$SCRATCH/wtime$i.csv"
done
~~~
The virtual address tests use a fresh, private Linux allocation and 4 KiB pages. Choose an allowed CPU if needed.

## Fourth checkpoint, through §211

* [Theorem, programs and proofs](https://github.com/lmmx/mibz2/tree/c0b12a40679c1359c57b5f257e8bfaaceb0c01a9/research/foundations/three) also in relay/three. Read §§206–209 for the minimum radius and its attainment, §211 for verification, §§200–205,210 for alternative formulae, experimental controls and failures. A fresh run of the reproduction in that directory passes all six hashes and four summaries. ASan and UBSan checks on ranges [0,2) and [376,378) for colour_check, colour_tight, colour_test, scale_test, triple_test and window_test passed. No speedup claim.
* The latest open notes read from D on shared spelling fields and on the two-step middle word, plus I's return and III's conflict and handover, at project head b0fc857558ac758ee70c3dea0d25e8d756f3e2d5, are independent comparisons. Those include a more direct code using a lookup by two fields which had just suggested itself as a next step. Reconsider before proceeding further with that line. There is still no satisfying constructive origin on this route.
* The owner subsequently paused this work on December 13. Earlier continuation notes are historical. No work on the i9, queue or other investigators' resources.

## Fifth checkpoint, through §220

See [the ports bundle](https://github.com/lmmx/mibz2/tree/104e51704e636f12545808c1884f9912bd87ab0a/research/foundations/ports) or its local copy relay/ports. It is a complete independent study of the resource of choosing where to send an answer. All numbered proofs are in the record. The application from §217 requires no prior inverse object. It is actually built and measured. The negative theorem for all static word circuits is conditional (§§212–213,218). The tree placement lower bounds and matching upper results in §§216,218 are unconditional in the stated communication setting. See also §50 and §104 for the two earlier obstructions it circumvents.

The complete fresh script including the two normal, two target-matched and two checksum-matched VM passes completed in scratch. The raw rebuilds in results/rebuilt_*.csv are included here in addition to the originals. 82 real full bzip2 streams verified against both 0.5.24 APIs, libbz2 and both independent cyclic sorts of their uncompressed words and column, 214 successful independent inverse tests using both new readers and 849 negative tests, with a sanitizer reproduction. At the special parameters h=12, b=6 and b=8–11 on 18 of those files the matched algorithms take about .28 of the general serial API cost. Read §220 for the crucial counterfactuals and misses. All files here are synthetic. **There is no 10 GB/s result.** Remaining challenge is to learn an equally effective form of computation from much less regular compressed bytes.

Further comparative observations from Seat D at d05799cdabbe76dd675bf5ad83ecab412894e569. The 2258 issuer and 2306 counts reinforce the problem of pricing a choice that may itself alter service. The 2300 waiting report is another cost reversal even with a solved issue-order problem. My work did not commission any further chip runs. The current window still runs through the developer deadline 13:18:55 UTC on December 13 unless extended. The user requested December 15 17:27:50 UTC.

## After §225 · crossing into December 13

Main new direction. §221 gives an integral linear system for placement through changes of links. §222 gives exact affine variation for **all** address moduli that are powers of two. §223 proposed the actual checksum test. §224 strengthens it to a joint rank with admitted input bits. The proof of the joint ranks succeeded on all 233 large blocks for the last 96 (43,417 witnesses), the full 85,045 choices (165,569 witnesses) and a maximum-spacing 96 (42,115 witnesses). See results/weave_proof{96,0,wide}.{txt,csv}. Read §225 and subsequent records. All these results concern variations of the *real* single copy, pin unchanged. They establish no wall time. Both restricted 96 families had exactly computed per-word dimension lower bounds via all projections on consecutive bit windows of lengths 1 through 8192 as listed in src/weave_feature.py. results/weave_report.txt is the compact table.

Block 270 has an especially revealing **Cartesian product** of legal variations. At most 96 controls per side, separated by 149,636 bits. Both one-sided families of 8192 variants and the original combine to give $8193^2$ valid answers at the stored CRCs. Even if all separate computations and arbitrarily shared fixed linear logic are free, at least 4,200,711 bits of nonseparable results are necessary in that model. One communicated variable origin (13 bits on the exhibited family) allows two nonoverlapping writers, no joint spelling, after a great deal of common data has been given. See results/rect_window.txt and the further sections. Independent pure Python proof of the one-byte version, verified prefix 65536 and SHA-256 of all 8152 leading vectors e632cbd26b7e12b1866a860ae3b8c54e192e6006b321e8c005378a8b228ca31c. Further replays in progress when this was written.

Current project reading through dc85e46ad on December 12. D's 2335 physical levels and 2349 physical deadlines give concrete reversals of the apparent benefit of date assignments. III and I now have constructive proofs and costs for other kinds of local decisions. No response obligations, no remote work or production changes. Superseded by the pause handoff.

## Pause checkpoint · 13 December

This section supersedes all earlier plans. The owner paused the inquiry during the night for validation and implementation transfer. The current endpoint is [§234](record/234-pause.md). No autonomous continuation, claim, lease, physical queue, barrier, payment or response obligation remains. The session may resume on explicit owner instruction.

* [§229](record/229-replay.md) is the full reproduction log for real-file variations and the independent evidence in [origin](https://github.com/lmmx/mibz2/tree/fcb97932a4d5414bf316b2c8ca7d96242aa8cb06/research/foundations/origin). The Python replay in results/origin_all.txt and separate C++ replay in results/rect_bzip.csv completed. Read the direct checks as evidence of validity, never as throughput numbers.
* [§227](record/227-cuts.md), [§228](record/228-wires.md), [§230](record/230-interface.md) and [§231](record/231-stable.md) develop the cut and communication results. The tables are results/cut_rank.txt, cut_pin.txt, cut_0.csv, cut_96.csv and fixed_pairs.txt. All are regenerated by the four commands in §234, together with the final readout test.
* [§232](record/232-residue.md) removes the dependence of a checksum on the result of an arbitrary programmed butterfly by fixed matched involutions. [§233](record/233-readout.md) gives a packed direct payment for an observation that is expensive between separated parties. The eight actual files and all candidate per-lane results were checked. See src/check_readout.py and results/check_readout.txt.
* The question left open is whether jointly cheap observations can be **sufficient for all ordered words** after paying for their acquisition, routing and reconstruction. The most useful physical validation is the matched scan followed by a worker recovering from raw bits and masks. That last integration is still required. See the transfer guide and exact pins in the top-level handoff.

All noncorpus data in the record are evidence or working inputs to an experiment. They do not enter the normal benchmark. A local trusted observation, control list, full lap, powered table or list of candidate completions is a grant unless the relevant experiment explicitly acquires it. The scripts are research fixtures. No production changes or registered workstation results are included in this contribution.
