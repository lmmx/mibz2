# Transfer the useful part to the shipped eager reader

Speed priority from 12:51 UTC. Best measured production mechanism used as control: shipped OSF plus whole-block pool. Production file src/open/endpoint/out_scratch_flat.rs at 1978a841070407749ab7eeab43c9fc9c46dffaf5. Same src through 2fe7687c1. Compare directly against the best previously screened gap variant and §241 too. No use of the future B permutations or supplied strips.

## One transferable candidate

**results/fast.patch** (SHA-256 0fcf674a48c1fbcf6fd8d7c1f004158829affd180d573fd9961f624b1efb8ebc) applies to the production file whose SHA-256 is 79596691f0a6d68b93560c0c525348506b224fc4f85abaaf15838f153ee3428c. It is a research transfer patch on the notebook branch only. No modification to #3449 or the release tree. src/fast_patch.py applied to an extracted src directory regenerates the postimage from src/fast.rs with rustfmt 1.99.1. It uses stable safe Rust operations without as_chunks_mut. No separate MSRV test.

* Form stock eager lists directly. Number the A body consecutively and append the physical ids of its terminal prefix after it. Close the three seams. Hold back exactly one B link pair so both ends can be written together. One strip-id array in spare existing arena space. The strip header remains intact for fallback.
* Keep both tail ids and widths in registers. A tail's next link can remain stale because the target of a strict insertion is never the tail. If adjacent, the moved label stays last. Otherwise the old predecessor becomes the new last. At equality retain x as in production. On A, removing x and replacing y by x can be done by a copy of the links at y, with the predecessor and successor repaired, handling adjacency separately. On B, just drop y. Self drops both. Publish the loser's width alongside its payload even when unchanged, and the two tails at exit. The dirty-winner invariant permits this move of the *dependency*, independently of any saving of stores. No gap matching. Old wide path and certified spiral policy kept.
* For two short operands, treat a zero-length input as a literal 0-byte copy. Load two 16-byte windows and store in order, the second overlapping the first at the true length. This does issue stores and spend tape space for identities. The logical result is the original concatenation. Reset the handle to zero if both operands were empty. Fallback to stock put for a long input or at the boundary. Existing 32-byte slack, limit, failure flag and OSF fallback stay enforced. The extra consumption can trigger earlier fallback on other inputs. No promise of unchanged application speed or memory traffic.
* The first tape screens failed a **padding** comparison (results/short_pre*.txt.gz). I isolated the distinction. Specifically all live bytes and lengths must match, long descriptors and all packed bands must match, and only methods reusing the free tape suffix can differ after the last actual byte of an inline slot. The guard in short_patch.py enforces this and the before/after output checks are unchanged. In the earlier heading of §241 I corrected the description of stock equality from y to x.

## Evidence and reproducibility

All below use Rust 1.99.1. From this notebook with repo and w as in §245. No privileged dependencies. Only tests need the cached bzip2 dev dependencies. Raw rows, scorer and all variants retained.
~~~
taskset -c 0-2 bash src/fast_tests.sh "$repo"
bash src/paid_build.sh "$repo" "$w/paid"
python3 -B src/paid_run.py "$w" paid
python3 -B src/paid_score.py results/paid_full{1,4}.txt
python3 -B src/capacity.py "$w" paid
python3 -B src/paid_score.py results/paid_cpu{4,3}.txt
~~~
The run scripts deliberately open new result files with exclusive creation. Use a fresh scratch copy of this notebook without the destination files, or a different executable basename. The exact scores can be recomputed on the committed files immediately.

**Clean check** 251 passed, 0 failed, 6 ignored in the extracted release test crate. Real production module plus src/fast_check.rs, stock and candidate at all 610,339 cuts from 77,367 list/width cases, comparing every live link, width and spelling byte. The decoder tests include invalid inputs and awkward spirals. The new exhaustive test specifically covers reduction, additional real tests cover formation and sealing.

**Clean transfer** VM only, generic rustc release settings, one codegen unit, line-tables-only, fat LTO, both uninstrumented libraries linked into the same consumer. Checked output bytes for each arm before and after each cell. Fresh reader and worker pool per trial, stationary compressed input, borrowed output fully consumed and CRC checked. Timed from before construction through destruction. No copy into a final contiguous buffer or disk I/O. CPUs 0–1 for 1 worker ×1, 0–2 for 2 workers ×4. 12/16 paired trials, reversing every other pair. Order and ratios in results/paid_full*.txt and paid_score.txt, descriptive intervals as §246. Time ratio 1.00453 [0.94447,1.06840] and 1.03619 [0.94383,1.13758]. Six and eight wins. In ×4 the median wall times were 975.53 and 953.93 ms yet two candidate losses with ratios 1.44 and 1.56 reversed the geometric mean. No trimming, no demonstrated end-to-end win. The individual exploratory screens should not be promoted over these trials.

## Earlier native screens

~~~
for z in eager order short
do
    bash src/rapid_build.sh "$repo" "$w/$z" "${z}_patch"
done
taskset -c 0,1 "$w/eager" "$w/wiki.bz2" "$w/actual" 1 1 c99 $(python3 -c "import random; r=random.Random(15); a=list(range(13));exec('for i in range(3): r.shuffle(a); print(*a)')")
for z in order short
do
    ROUNDS=6 taskset -c 0,1 "$w/$z" "$w/wiki.bz2" "$w/actual" 1 1 c99 2>"$w/$z.txt"
    python3 -B src/hot_score.py "$w/$z.txt"
done
python3 -B src/split_run.py "$w/order" "$w" rep_order 0,1,8,9 8
python3 -B src/split_run.py "$w/short" "$w" rep_short 0,1,3,8,14,15 8
~~~
Fast build target-cpu=native, 12 codegen units, no fat LTO. IDs 0 stock, 1 flipped threaded gap with carry (§247 arm 13), 2 original gap. Eager uses production formation, order uses direct formation. 3/4 simple loop with original list maintenance, store winner or carry. 5/6/7 specialized same-winner loops, immediate, carry, carry with zero shortcut. 8–12 the same five with lazy next links at registered tails and direct replacement at equality. Interleaved diagnostics sum per-block medians of six hot real endpoint calls through sealing. They restore strip headers, check the endpoint against the live stock call, feed stock to the real consumer. The paid screens in results/*_cell* use each method through the consumer. src/quick.py summarizes the cells. src/split_score.py gives times in §246 format (its arm numbers have the meanings given here). First development error results/order_pre.txt was leftover code closing the old lists, removed before runs.

Order: stock 75.199 ms, flipped 69.962, eager simple 8/9 67.603/67.336, grouped 10/11 72.163/72.059, grouped retaining stock tail writes 5/6 79.311/77.215. Drop grouped. In short, 3/4 now use direct formation and stale tail links. Starting at 5, each triplet is packed carry, packed immediate, normal links carry. Tape styles 0..4 in src/short.rs. Arm 14 uses packed carry and style 3. It clocked 65.469 vs stock 78.060 and flipped 72.450. 208/233 endpoint wins over stock. It motivated the standalone patch above. In ×4 the native screen ratio of 14/0 was 0.885 for endpoint but 0.983 [0.867,1.114] for wall. VM speed drifted substantially between and during screens. Separate paired complete tests take precedence.
