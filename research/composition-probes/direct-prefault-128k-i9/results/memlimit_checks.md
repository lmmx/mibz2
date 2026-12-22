# Hard Physical-Memory-Limit Checks (Docker cgroup v2, zero swap)

Run on VM (4 vCPUs, `PROV128_FORCE_WORKERS=4`, Docker `--memory=<M>m --memory-swap=<M>m`,
zero network, minimal local scratch rootfs containing only `checks`, its `ldd` libraries,
and `refuse_madvise.so`). Exit `137` = Linux cgroup OOM kill (expected below working set).

| corpus | limit (MiB) | env | arm | exit | exact | direct | VmHWM (MiB) | calls | failed |
|---|--:|---|---|--:|---|---|--:|--:|--:|
| `text-x8.bz2` | 256 | normal | `direct-plain` | 0 | yes | true | 113.7 | 0 | 0 |
| `text-x8.bz2` | 256 | normal | `direct-mpw-block` | 0 | yes | true | 110.6 | 64 | 0 |
| `text-x8.bz2` | 256 | normal | `direct-mpw-128k` | 0 | yes | true | 112.1 | 520 | 0 |
| `text-x8.bz2` | 128 | normal | `direct-plain` | 0 | yes | true | 111.6 | 0 | 0 |
| `text-x8.bz2` | 128 | normal | `direct-mpw-block` | 0 | yes | true | 110.8 | 64 | 0 |
| `text-x8.bz2` | 128 | normal | `direct-mpw-128k` | 0 | yes | true | 110.3 | 520 | 0 |
| `text-x8.bz2` | 96 | normal | `direct-plain` | 137 | no | n/a | oom | — | — |
| `text-x8.bz2` | 96 | normal | `direct-mpw-block` | 137 | no | n/a | oom | — | — |
| `text-x8.bz2` | 96 | normal | `direct-mpw-128k` | 137 | no | n/a | oom | — | — |
| `text-x8.bz2` | 48 | normal | `direct-plain` | 137 | no | n/a | oom | — | — |
| `text-x8.bz2` | 48 | normal | `direct-mpw-block` | 137 | no | n/a | oom | — | — |
| `text-x8.bz2` | 48 | normal | `direct-mpw-128k` | 137 | no | n/a | oom | — | — |
| `text-x8.bz2` | 128 | ENOMEM | `direct-mpw-block` | 0 | yes | true | 111.7 | 64 | 64 |
| `text-x8.bz2` | 128 | ENOMEM | `direct-mpw-128k` | 0 | yes | true | 109.3 | 64 | 64 |
| `wikidata-x4.bz2` | 1536 | normal | `direct-plain` | 0 | yes | true | 870.1 | 0 | 0 |
| `wikidata-x4.bz2` | 1536 | normal | `direct-mpw-block` | 0 | yes | true | 871.4 | 932 | 0 |
| `wikidata-x4.bz2` | 1536 | normal | `direct-mpw-128k` | 0 | yes | true | 871.3 | 6524 | 0 |
| `wikidata-x4.bz2` | 1100 | normal | `direct-plain` | 0 | yes | true | 870.8 | 0 | 0 |
| `wikidata-x4.bz2` | 1100 | normal | `direct-mpw-block` | 0 | yes | true | 871.8 | 932 | 0 |
| `wikidata-x4.bz2` | 1100 | normal | `direct-mpw-128k` | 0 | yes | true | 871.4 | 6524 | 0 |
| `wikidata-x4.bz2` | 1024 | normal | `direct-plain` | 0 | yes | true | 871.4 | 0 | 0 |
| `wikidata-x4.bz2` | 1024 | normal | `direct-mpw-block` | 0 | yes | true | 871.3 | 932 | 0 |
| `wikidata-x4.bz2` | 1024 | normal | `direct-mpw-128k` | 0 | yes | true | 871.6 | 6524 | 0 |
| `wikidata-x4.bz2` | 512 | normal | `direct-plain` | 137 | no | n/a | oom | — | — |
| `wikidata-x4.bz2` | 512 | normal | `direct-mpw-block` | 137 | no | n/a | oom | — | — |
| `wikidata-x4.bz2` | 512 | normal | `direct-mpw-128k` | 137 | no | n/a | oom | — | — |
| `wikidata-x4.bz2` | 1100 | ENOMEM | `direct-mpw-block` | 0 | yes | true | 871.4 | 932 | 932 |
| `wikidata-x4.bz2` | 1100 | ENOMEM | `direct-mpw-128k` | 0 | yes | true | 869.6 | 932 | 932 |

Note: `docker` image `mibz2-prov128-memcheck:local` was removed after the run.
