claim: decoder-composition--whole-output-page-provisioning
by: antigravity
outcome: partial
evidence: research/composition-probes/whole-output-page-provisioning/README.md, bench/cooperative/bench-whole-output-hugetlb-i9.json, candidate 3738caba92e9c858fdf7d48e0edd7c0f7b4a07a2, baseline a972f97e0efc258ab0c9eb900e74c2f146e4f9a2, registration SHA-256 fd57bb6425cc9cd59bc9f3f06fd9c44d2b178d113c8b969b4f6ecd551eaca4ef

Completed #3437 physical evidence (0c3947eaf, i9 Wikidata x4 10T) splits the
45.86 ms decode_parallel vs pooled-lent gap (177.77 vs 131.91 ms) into 19.61 ms
streaming-vs-pool (paid-stream 151.52 ms) and 26.25 ms whole-output allocation
and faulting (sys_s 0.284->1.372 s, LLC load misses 1.77M->5.81M). Completed
#3429 physical evidence (3c590ec41, Wikidata x1 10T) scored 0.9962 [0.9802,
1.0125] (NOT-ESTABLISHED, CPU +11.1%) under ordinary 4 KiB allocation.

Diagnosed #3466's mremap EFAULT with strace and /proc/self/maps: interior 2 MiB
MADV_HUGEPAGE splits glibc's mmap VMA, causing all 3 growth mremaps to return
EFAULT (4.46x slower, +647 MiB RSS); MADV_NOHUGEPAGE sets VM_NOHUGEPAGE without
merging VMAs (still 3/3 EFAULT); single-reserve interior advice still hits
EFAULT on underestimates (+200 MiB RSS). GLIBC_TUNABLES=glibc.malloc.hugetlb=1
advises the entire VMA (1 VMA, 0 EFAULT, 4/4 mremap OK, -98.9% minflt, -53.5%
sys_s). Misaligned mremap moves split earlier PMDs (explaining #3466's 120 MiB
AnonHugePages); zero-unsafe fallible two-step online growth (assemble_guided,
4x first epoch + try_reserve_exact) cuts VmPeak 41.8% (1452->845 MiB probe;
2009->1278 MiB x4) and retains 616-649 MiB live 2 MiB AnonHugePages.

RLIMIT_AS suite passed 24/24 across the three #3294/#3430 680 MiB pressure
cases and 16/16 on random/text (hugetlb=1 adds 0-2 MiB VmPeak/VmHWM);
pool-econ-* also passed wikidata-x1 at 680 MiB where doubling aborted. Local
2-vCPU KVM screen confirmed -92-97% faults and lower user CPU, but exposed
small-RAM KVM defrag variance on 839 MiB (sys_s 331-5658 ms), confirming
physical 128 GB i9 measurement is needed before any custom allocation port.

Registered schema-2 cooperative mechanism plan bench-whole-output-hugetlb-i9
(2x8 rounds, 1800 s, 10T unpinned i9, Wikidata x4 + text-x8/text/random, 5 arms
from one SHA-checked staged release binary recording API, wall, user/sys_s,
minflt, RSS/VmHWM, VmPeak, AnonHugePages, THP and tunable). Production source
and queue are unchanged; active #3430 and whole-spare-prefix are not duplicated.

Next: independent exact-head review (Verdict: FIT TO QUEUE) and green CI, land
registration, acquire one completion row behind releases, score final evidence.

incidents: none
