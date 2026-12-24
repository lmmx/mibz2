# w-route-stop--verify-mechanisms: adversarial check of W1 (10 GB/s route STOP), lens MECHANISM SPACE

**Status: IN PROGRESS.** Independent verifier of `w-feed-w-composition.md` W1 (`w-route-10gbs-stop`). Build-free:
Python 3 + numpy on the immutable bundle and records only. Charged decoder CPU (x1 ms, 233 Open blocks,
10t_direct, 0.5.35), search effort and measured wall are kept apart.

## Claim tested

10 GB/s (83.88 ms wall, fresh `decode_parallel`, Wikidata x4, ten workers, i9) is not reachable on 10t_direct at
realistic prices; binding FT + MEM + SHARE. The STOP is only as strong as its family list (front, construction,
output-memory E1, scheduling, CRC, visits). This file looks for an omitted or mispriced mechanism class that cuts
the call within fresh-output semantics.

## Classes examined (filled in as the work proceeds)

1. Bodies on the fresh-output path itself (fault count, fault cost under DRAM contention, page zeroing, output
   write traffic).
2. Work moved under memory stalls.
3. Finish/Plan reordering across workers.
4. Super-additive pairs on a shared resource.
5. A visit-structure body.

## Verdict

Pending.
