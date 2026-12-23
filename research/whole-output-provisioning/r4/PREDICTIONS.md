# Predictions for `bench-decode-into-i9`

Written 22 December 2026, before the prototype was timed on any Wikidata input or on the i9. Known when
writing: r3's i9 result, where a kept buffer alone, and scratch alone, were timed on the same corpora; and
this directory's VM runs on the small guards (README.md, "The small-output regression").

Ratios to v0.5.35's `decode_parallel`, default build. The range is where I expect the point estimate.

| quantity | Wikidata x4 | 1,200 distinct | why |
|---|---|---|---|
| `api`, first and later calls | 1.00 (0.99-1.01) | 1.00 (0.99-1.01) | the direct route's code is untouched |
| `into`, later calls | 0.855 (0.83-0.88) | 0.895 (0.87-0.92) | r3: buffer 0.894 and 0.923; scratch 6.1 and 7.6 ms more |
| `into`, first call | 1.00 (0.98-1.01) | 1.00 (0.98-1.01) | the same new pages |
| `bare`, later calls | 0.895 (0.88-0.91) | 0.925 (0.91-0.94) | r3's `B` |
| `once`, later call and its release | 1.00 (0.98-1.02) | 1.00 (0.98-1.02) | the same pages, supplied and given back |
| `plain`, later calls | as `into`, within 0.01 | as `into`, within 0.01 | the same warm pages |

| quantity | predicted |
|---|---|
| sequences, `into`, first lap with every free | 0.81 (0.78-0.85) in each order |
| sequences, `plain`, first lap with every free | largest first as `into`; smallest first 0.93 (0.87-1.00): each larger file replaces the buffer |
| text, 10 threads, later calls | `into` 0.93 (0.85-1.00); `bare` 1.11 (1.07-1.15) |
| text-x8, later calls | `into` 0.93 (0.87-1.00) |
| random, later calls | `into` 0.95 (0.87-1.01) |
| small-32, later calls | `into` 0.85 (0.75-0.95) |
| x4 at 4 threads, later calls | `into` 0.96 (0.92-1.00), `plain` the same |
| mixed at 4 threads, first lap with every free | `into` 0.93 (0.88-0.98), `plain` 0.97 (0.90-1.03) |
| text at 4 threads, later calls | `into` 0.97 (0.92-1.02) |
| peak RSS, `into` | within 2% on Wikidata and the sequences |
| held between calls after x4 | 0.90-0.95 GiB with `into`, 0.07 with `decode_parallel` |

(The rule was tightened after review and before any i9 row; no figure here was changed.)

Classes: UNCHANGED, MATERIAL, NO COST, HOLDS, RESOLVED, NO LOSS, WITHIN. Least sure: RESOLVED (the i9's
glibc may differ from the VM's 2.39) and `plain` in a growing sequence.
