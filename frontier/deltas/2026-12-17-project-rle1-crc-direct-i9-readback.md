claim: decoder-composition--project-rle1-crc-direct-i9
by: codex
outcome: done
evidence: [final bundle](https://github.com/lmmx/mibz2/blob/2cff7298f57a86d4d46b56f894a1eef8a9cd223a/bench-project-rle1-crc-direct-i9/20261217T010956Z-d4439e38547c-batch-0001.tar.gz), [receipts](https://github.com/lmmx/mibz2/tree/b2978a13a141b9040881e3b6c0f93f7d2749eaa1/receipts/bench-project-rle1-crc-direct-i9/20261217T010956Z-d4439e38547c)
verdict: probe-pass

## #3588 · ADVANCE-STANDALONE-COMPOSE

Wikidata ×4 (838,800,784 B) returned as a fresh contiguous vector at ten unrestricted threads took **163.805 ms (5.121 GB/s)** for project. Its paired API ratio was 0.9581 [0.9436, 0.9728] against .31 and 1.0271 [1.0118, 1.0427] against prod3491, the #3577 production tree. Project loses to production despite a positive standalone result. All 400 measurements succeeded across 16 paired rounds per corpus. Only this registration contributes evidence, excluding earlier withdrawn plans.

| Arm | Median API ms | GB/s | Process wall ms | CPU s | Median peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stock | 171.108 | 4.902 | 282.15 | 1.84495 | 906.56 |
| prod3491 | 160.055 | 5.241 | 271.05 | 1.73690 | 904.30 |
| Carried | 168.907 | 4.966 | 280.10 | 1.82455 | 904.92 |
| Lifetime | 171.597 | 4.888 | 283.00 | 1.85180 | 897.03 |
| Project | 163.805 | 5.121 | 275.80 | 1.77825 | 896.95 |

Carried/stock measured 0.9818 [0.9741, 0.9897]. Separating the buffer lifetime cost time at 1.0245 [1.0099, 1.0393] versus carried. Read-only page projection improved on lifetime at 0.9525 [0.9370, 0.9682]. Against production, project wall was 1.0180, CPU 1.0268 and median paired RSS 0.9911. All guards passed. Random API was 1.0152 [0.9748, 1.0573] against stock, leaving uncertainty above 1.05.

Keep projection as a separate research idea. Any further comparison should isolate it on the production path and retain tests for runs across page seams, fallback and malformed CRCs. Prefer #3481 qbase for a first 0.5.33 transfer. No adoption follows here.

The reviewed runner survived squash merge #3588 and queue PR #3599 at its exact pin. [Ready dispatch](https://github.com/lmmx/mibz2/actions/runs/49947004997) led to one physical attempt with 1,169 seconds of measured effort from a budget of 2,400.

[Full scorer output, source roles, checksums and replay](../../docs/journal/2026-12-17-project-rle1-crc-direct-i9-readback.md)

incidents: none
