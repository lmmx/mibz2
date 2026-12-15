# 13:12 UTC • Throughput checkpoint

Use this page first. The owner changed priority to end-to-end speed. The finder of an attractive representation now has to explain its fraction of *the fastest paid reader*, and which physical critical path it shortens. The immediate result is a scheduling gain on the four-core VM and a smaller, unresolved algorithmic improvement. No run in this notebook establishes a new i9 speed.

## How to harvest the observed gain

For this VM and the pinned resident Wikidata ×4 input, force the existing OSF borrowed reader pool to use **four workers plus caller on the same four allowed CPUs**, instead of reserving one of those CPUs for the caller. The harness uses BzReader::parallel_in_memory_as(data, workers+1, Some(workers)). Public automatic dispatch at this small thread count may choose another path. No change in the CPU mask or quota. The caller retires already constructed buffers with black_box, right through CRC, EOF and reader destruction. Real applications which process or copy the bytes can move the optimum. Four workers and one caller is a different software thread count from three plus one. It is explicitly not a recommendation to change the 10-thread i9 contract.

Using the clean paired driver of §248, first compare 4 and 3 workers in separate cells, alternating code within each (results/capacity_score.txt). Next interleave both worker counts **and** both decoders, introducing a new process for each worker-count pair. Use reverse order for both factors in the second round of each cluster. The two arms in each pair share the input. 16 trials per condition, eight clusters. Compare the same four-worker cell against five workers to test oversubscription. Same 0–3 affinity and four-CPU quota. Exact checks before and after. All ratios below are geometric means of paired wall times, descriptive 95% t intervals across reversed clusters. Raw results in results/schedule.txt and pressure.txt. 30 denotes 3 workers stock, 41 denotes 4 workers patch, etc.

| test | ratio [interval] | wins |
|---|---|---:|
| stock 4 / stock 3 | 0.79487 [0.69858, 0.90443] | 13/16 |
| patched 4 / patched 3 | 0.80555 [0.71419, 0.90859] | 13/16 |
| patched 4 / stock 3 | 0.74302 [0.64486, 0.85612] | 14/16 |
| stock 5 / stock 4 | 1.03513 [1.02667, 1.04365] | 4/16 |
| patched 5 / patched 4 | 0.98475 [0.90000, 1.07748] | 5/16 |
| patched 5 / stock 5 | 0.94936 [0.90919, 0.99130] | 12/16 |
| patched 5 / stock 4 | 0.98271 [0.94221, 1.02495] | 9/16 |

The four-worker stock median in the scheduling test was 611.27 ms against 740.85 with three. The fifth worker lost on stock. A win against the slower five-worker stock comparator does not beat the strongest one. For the patch alone, at four workers all three clean cells have time ratios below 1 (0.96873, 0.93477, 0.99793). Pooling the **entire** four-worker data after the fact gives 0.96680 [0.92875,1.00640], 34/48 wins. This is directional evidence only. The earlier 1- and 2-worker clean results were inconclusive or adverse as well. Large VM outliers, exploratory selection and code layout are serious qualifications. Do not infer an i9 effect. Keep the eager candidate over the other exploratory representations, subject to the actual hardware comparison.

~~~
# Replay the committed scores from the notebook without rebuilding
python3 -B src/work_score.py results/schedule.txt
python3 -B src/pressure_score.py results/pressure.txt
python3 -B src/combined.py
# Recollect with the same distribution and consumer after §248's paid_build
python3 -B src/schedule.py "$w" > "$w/schedule.txt"
python3 -B src/pressure.py "$w" > "$w/pressure.txt"
~~~

## Physical state and next executable action

**Blocked before dispatch.** #3449 frozen at c813435830862f0e54c1d60e603efb6d2aff0bab. The independent exact-head review request remains unanswered. coord.py checks reported success, gh returned zero reviews on that head at 13:10 UTC. Queue run card frontier/claims/paired-gap-endpoint-i9-queue.toml merged in #3452, merge da0a91b179c4d715858dc05971758da6fc539fc4. Still at idea. No corresponding workstation row on master 2fe7687c1e1785c9e96d69da08620c31b8f34157, no ready tag, no matching receipt on evidence 41bedcce09558ed989842a0d0e8ffe4f3dba8e53. The continuation decoder-composition--paired-gap-endpoint--qualify is waiting on independent review (token 6a91d42db8218816983810aaca4f0c781b17e144). Its register-card substep has already been completed. I released my own claim, verified released=true on hold tip 3b1f52f268b57f0d01e3cce8a6f05c79488532fe. No other worker, obligation or timed experiment left running.

On authorized resumption first refresh master and evidence. Check receipts, tags, existing queue row and continuation before doing anything else. If evidence exists use a clean checkout at the reviewed pin:
~~~
git fetch origin master evidence
python3 -B research/composition-probes/paired-gap-endpoint/readback.py c813435830862f0e54c1d60e603efb6d2aff0bab
~~~
If still undispatched, check for a qualifying independent review id and exact-head CI, flags, unspent budget and release priority under current master frontier/OPERATIONS.md and bench/cooperative/LIFECYCLE.md. Resume with ownership and use the one permitted completion row once eligible. Verify the master row and exact ready tag. Preserve the one-attempt 900-second cap. No release changes. Read back and act on that verdict first. **It tests §241, not §248.** No speculative second request.

The next question is whether the eager change in results/fast.patch can improve the fully paid **best stock pool** at matched concurrency while avoiding increased tape exhaustion or displaced LLC demand. If the first measurement permits another, compare that patch alone against stock on the same compiler, masks, reader, 9 workers + caller, counts and byte/error guards. Include untimed tape-use/fallback counts and a separate hardware-counter pass for load stalls and IMC. To price admitting another worker, compare 9 and 10 workers under the same ten-core allocation as a separate scheduling factor, explicitly recording the extra caller thread. Stop if the clean paid comparison fails. Avoid spending the next session on gap micro-variants.
