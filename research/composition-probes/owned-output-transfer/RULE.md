# Fresh destination transfer • freeze 0

Source cb1d3f1beb1ce35c269798c526f4488a40e6f488, release 0.5.39.
Only standalone overlays here. No queue, dispatch, production changes or release.
Question: can we eliminate the cost of *reinitializing* bytes on the way to an
owned destination? Price an ordinary new Vec each call. No pool across calls,
pre-fault, changed allocation API, unsafe addition, missing validation, changed
error (including bit and block), frame demand, permutation or BWT work.

## Prior evidence and ceilings

Fetch the unmerged work with
`git fetch origin claude/loving-goodall-dg1hv3 claude/kind-davinci-g6kqat`.
Use git show PIN:PATH. Do not infer status from branch names.

* 368967391, research/composition-probes/fresh-output-pay-once/{LEDGER,BOUNDS,TRAFFIC,ideas/FRONTIER,i9-frame-pool/README}.md.
  125.77 ms x4 at 0.5.38. The old 251–254 core-ms for 219,900 faults
  (0.5.35) includes scratch. 838,800,784 unique result bytes require
  204,786 base pages rounded up (plus possible alignment spill), assuming
  4 KiB private dirty base pages. The new mapping already comes lazily
  zeroed. Replacing it with eager resize adds a pass. The 10–20 ms paper
  upside and line-price forecasts are not measurements. A2 removed 133.65 MB
  fill but added 160 MB i9 reads, ratios 1.0044/1.0042, STOP (#4104).
  Dead-line fill and compact dictionary closed on price. Stage pools v1/v2
  passed counts only. Shared frames saved 9.43 ms, failed two small guards,
  verdict LAZY_PAGES (#3987 saved 2.75 ms despite +73 MB reads). No rerun.
* a7e2fee26, research/explorations/paid-inversion-climb/DECISION.md:
  OM1 6 planners/4 finishers, window 24 STOP, needed 9.7–14.3 cycles/line
  vs ~3, wrong sign at eight workers. OM2 late buffer unchecked and small.
  E1 paced eviction checked negative. See also local-finish-schedule/README.md
  here in the parent directory. Worker teardown STOP, known lengths x4
  0.969 [0.938,1.001], distinct 1.004 [0.971,1.038] on VM.
* At the source pin, docs/journal/2026-12-22-fresh-output-matched.md,
  research/explorations/contended-first-touch/readback/score.txt and
  frontier/dead-ends.tsv. The ~70 ms matched repeat difference was VM only.
  Paced 10-worker shared fresh premium 12.5 ms vs ideal 13.0, excess
  -0.5 [-0.8,-0.0] ms on i9. Contention STOP. Block and 128 KiB prefault
  STOP (x4/distinct 1.0373/1.0289 and 0.9911/1.0103). UFFD tile install
  0.953/1.007 and settle then install 0.933/0.933 missed the VM gate.
* frontier/deltas/2026-12-24-owned-huge-first-touch.md and sibling
  owned-huge-first-touch/README.md. R/G STOP despite VM 0.875/0.927:
  fragmented 1.159. A 1.023 fragmented, guard misfired 59/64, A/P
  0.944/0.987 missed. No i9 eligibility. Do not reopen.
* #3628 already grows with plan carry and a geometric prefix-copy bound.
  A4 and pool-ideal-delivery/reuse classified reader buffers. Test a
  different boundary here, the direct plan's last intermediate and its
  handoff into the final Vec. Never assume the reader's saving transfers.

## Decision before measurement

Limit 8 hours local, at most 12 paid variants. First trace actual growth,
allocation and fill. Only build for a measured removable >=1 MiB of
maintenance traffic or 256 base pages on one training input. Explore
(a) avoiding prefix relocation and eager extension on underestimates,
(b) avoiding destructive handoff between short and long jobs without
changing the tape, (c) final store redundancy if substantial. Distinguish
algorithmic reads/writes from DRAM. Include allocation, classification,
copy, initialization, validation, join, shrink and fallback. Report caller
drop separately. No subtraction of recycled timing. No speed inference
from VM. Local direct forced at four, fresh process. Training x1 and
synthetic expansion. Reserve x4, d1200 and changed synthetic layouts for a
frozen confirmation. Rank by measured avoidable bytes, faults, whole CPU
and construction, not best wall sample. Stop incorrect or unsafe variants.
Advance to proposal only with >=50% reduction of targeted redundant bytes
or >=5% fewer total minor faults on the affected training case, no >10%
median CPU or peak regression there (at least 5 pairs). Freeze controls
and held-out rule separately before reading. Negative outcomes stay closed.
