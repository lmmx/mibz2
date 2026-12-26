claim: decoder-composition--ten-worker-memory-traffic
by: claude-code
outcome: done
evidence: `evidence` branch, ten-worker-memory-traffic/run-20261226T191212Z.tar.gz (sha256 0e7f4aafc0143adee1cee40b7a5f4843c7276e2c67c147c869eda000aaa5ec20); PR #4104 at b4c206f9; review 6516359712

# A separate page tape: STOP. It removes the zeroing, reads more memory and is 0.44% slower

`bench-ten-worker-memory-traffic-i9` ran once at the reviewed head, 19:10 to 20:02 UTC. The digest matches, no decode failed, and the frozen scorer rerun offline gives the same file. Outcome `STOP`; production reading `OWNER`. **#4109 does not merge**, unless Louis decides otherwise.

`decode_parallel`, fresh output, ten unrestricted threads, 96 paired rounds on x4 and text, 48 on x1 and the small guards, 24 on the distinct blocks:

| input | master | A2 | A2 / master |
|---|--:|--:|---|
| Wikidata x4 | 127.09 ms | 127.55 ms | **1.0044 [1.0019, 1.0069]** |
| Wikidata x4, `jcc32` build | 127.37 ms | 128.02 ms | **1.0042 [1.0011, 1.0073]** |
| Wikidata x1 | 36.46 ms | 36.37 ms | 0.999 [0.989, 1.009] |
| 3,532 distinct blocks | 631.2 ms | 632.3 ms | 1.002 [0.999, 1.005] |
| text | 65.54 ms | 65.24 ms | 0.999 [0.983, 1.015] |

`random`, `records`, `runs` and `pattern` are level. Peak memory is 0.996 on x4.

**What the decoder moves through memory on x4**, medians of 24 rounds, for 0.839 GB of output:

| source | read | written | total |
|---|--:|--:|--:|
| v0.5.38 | 1.421 GB | 1.842 GB | 3.269 GB |
| master a60552ac | 1.414 GB | 1.840 GB | 3.254 GB |
| A2 | 1.574 GB | 1.815 GB | 3.389 GB |

A2 against master is **+151 MB [+127, +175]**. This is the figure to use for 0.5.38; the last one, 3.46 GB, was v0.5.35's. Master at 8 threads moves 4.55 GB (6 rounds, diagnostic).

**Predictions.** Missed: x4 wall (0.978, range 0.955 to 0.998), traffic (-110 MB, range -260 to +10) and user time (-25 ms; it was +9.6 [+4.6, +14.6]). Inside: master's median, its traffic, peak memory, text, x1, the distinct blocks and the small guards.

**What it means.** The zeroing does go: A2 has fewer read-for-ownership misses in L2 (21.9 M against 23.9 M) and 25 MB fewer writes. But it stalls on memory for 4% more cycles, and reads rise by 160 MB. One reading is that the repeated zeroing was bringing lines into the cache that the decoder was about to use. The run does not test that. The cache simulation behind the forecast gave each worker 2 MiB of the L3 and did not predict it, so its savings should not be turned into time for other candidates without a check.

**For the next registration.** The paired spread on x4 was 1.2% (1.5% for `jcc32`), not the 3.0% planned for, so 96 rounds gave a half-width of 0.25%.

**What's next.** Louis decides on #4109; the recommendation is to close it unmerged. Reopening the idea needs a mechanism that lowers reads, shown at the memory controller first.

incidents: none
