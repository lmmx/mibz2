# Result at the first checkpoint

9 complete balanced paired rounds. VM only. [Summary](results/one/summary.tsv)
by exact empirical paired bootstrap of the median (for nine points the
second and eighth sorted ratios). [Individual observations](results/one/observations.tsv),
[untimed byte checks](results/one/check.tsv), [build](results/one/host.txt).
All 932 admitted walks on each route actually used T. Every read consumed
the expected 838,800,784 bytes, 1,724 blocks and fold 2207528678264994632.

| Route | T/C wall | T/S wall | T/C CPU | T/C peak RSS |
|---|---:|---:|---:|---:|
| Calling thread, OpenCells | 0.9126 [0.8914, 0.9605] | 0.9089 [0.9022, 0.9300] | 0.9115 | 1.0299 |
| BzReader, 3 lazy workers | 0.9939 [0.9806, 1.0911] | 0.9785 [0.8209, 1.1467] | 1.0078 | 1.0516 |
| BzReader, 8 requested | 0.9761 [0.9239, 1.0189] | 0.9694 [0.8919, 1.0767] | 0.9382 | 1.1079 |

**Seq supports the signal. W3 and D8 unresolved.** 0.8906 lies marginally
below the Seq interval. Do not promote that incidental point estimate.
The [independent rerun and pool](https://github.com/lmmx/mibz2/commit/df27bedd6)
also found a serial gain but used a different pool, compiler and scheduler.
Here W3 paired wins are 5/9. D8 is eight active workers on a VM with
five vCPUs and a four-core quota. Observations include scheduler variance.
The two controls vary markedly among rounds. No causal attribution.
CPU is in Linux process clock ticks, 100/s. RSS includes the resident
compressed input and allocators. Only observations.tsv is timed evidence.
The verify-only processes also hold the independent raw reference.

Seq and lack of an established W3 loss pass the physical-question gate.
At the same time a single worker retained up to **2,219,776** bytes for
the 96 vectors and their backing arrays. D8 median relative peak memory
is above 1.10. The second grid will test the contemplated bounded form.
No tag or signal.
