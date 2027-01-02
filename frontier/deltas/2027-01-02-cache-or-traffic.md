claim: cache-or-traffic
by: claude-code
outcome: done
evidence: `evidence` branch, cache-or-traffic/run-20270102T011437Z.tar.gz (sha256 200b8eff1323547a1ada31cc70b3dbc0d6ab21c3cd81cd39da6d11fe897ffeca), run bench-cache-or-traffic-i9 at 7d6ddeb17895faf680d0e0bfae3737561a1f0075; PRs #4269 and #4270; review comments 8292435634 (not fit) and 8292719792 (fit)

**What was asked:** a decode is dearer beside another decode. Is that lost shared cache or memory traffic?

**What I found:** NOT SEPARATED, for either half, on both files. Five cores reading 1 MiB give 67% (x4) and 54% (c04) of the decode's rise without taking cache or moving memory, and the movers add 40% and 44% of its misses. Both limits were a third. No share of the cost is given to either cause.

Seen in the same rows, and not judged:

- one decode on five cores moves 2.5 to 3.0 GB/s alone, and the machine moves 25 to 27 GB/s with a second beside it, so most of that traffic follows from the two not fitting in the cache together;
- others' traffic costs a decode under 3% with up to 16 GB/s in all, 11% to 14% at 27 to 28, and 68% to 81% at 34;
- a shared cache that others read at full speed costs 9% to 10% by itself.

**What changed:** the result is in `research/explorations/cache-or-traffic/`, the performance model page says it, and the queue row is retired. Nothing in production.

**What's next:** prefer a smaller set of live tables. The README registers a successor that changes the decoder's own live set and uses no synthetic neighbour. It is not started.

**Caveats:** one machine, one release, Wikidata only. The speed of the 1 MiB readers was not recorded, so their cost is not shown to be one a decode causes. The ten-thread pool's own traffic was not measured.

**Incidents:** the holders' miss count read 1.30 to 1.33 times the memory controller's, where it was expected to fall short. It overstates refetching, which passed, and changes no verdict.
