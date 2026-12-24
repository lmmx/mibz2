# Contended first touch (research; no production change)

Is the excess system CPU of a fresh `decode_parallel` (about twice the single-thread price) page-table or mapping
contention, page allocation and zeroing bandwidth, or another cost, and is any of it removable inside the whole-span cost?

* `PREDICTIONS.md`: mechanisms, cost model, numeric predictions Q1 to Q15, the frozen decision rule. Registered before any run.
* `ft_probe.rs`: the measured program (an example built against the unmodified v0.5.35 source). `micro W shared|separate
  fresh|populated PACE_NS DUMP` writes the x4 output's bytes in x1's 932 block-sized segments with W pinned workers;
  `insitu THREADS INPUT` times one first call of the public `decode_parallel` and the drop of its result.
* `ft_run.py`: phases `time`, `count`, `imc`, `profile`; every counter group in its own `perf stat --delay=-1 --control fifo`
  process so that only the bracketed region counts; cell order rotated per repetition.
* `score.py`: the readings, the predictions and one VERDICT line; `score.py --selftest` forces every verdict class.
* `test_fifo.py`: protocol test with a fake `perf` (VM and CI have no PMU).
* `run.sh [validate]`, `.just/contended-first-touch-i9.just`: the recipe; `validate` needs no PMU.

The memory-only result (what perfect provisioning could take off the critical path of a spin-paced workload) is reported
apart from any full-decode figure; the in-situ cells are the only full-decode readings and cost nothing to change.
Out of scope: block-sized or 128 KiB `MADV_POPULATE_WRITE` (#3884, #3895), a kept buffer or `decode_parallel_into`
(#3892, #3903, #3899), huge pages.
