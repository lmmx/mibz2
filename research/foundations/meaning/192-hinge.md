# All the repairs for (almost) the price of none · 21:48–21:53

In a spelling fibre of m addresses choose a fixed cut h. On ranks below h apply §190. On ranks from h upward apply it with both axes reversed (address $a\mapsto U-1-a$, rank $j\mapsto m-1-j$). That means keep upper-envelope placeholders from the right. They decrease when real entries are learned. The two do not interfere since the first side never exceeds its eventual address and the second never falls below. There is no coupling of comparisons across the cut even at intermediate writes. Use $h=\lfloor m/2\rfloor$, $U=$ number of physical ranks before the line tail padding. The largest interval needing refresh on a later reveal is now at most $\lceil m/2\rceil$. Cut placement is not optimized.

src/hinge.hpp, mature.cpp, with the §191 files. Same build flags and input. The solver in clearance.hpp handles both modes. In this mode the fields of every ranked group are scalar cells after first installation. All their update obligations in §190 are generated before the scheduling computation, independently from how the actual writer obtains ready values. The writer uses just the deposited sources and repeatedly recomputes whether a pointer can be formed from them. Match counts, all 2,586 D control points, every address and letter, actual table equality, bytes, CRCs and the output folds. results/mature.txt, .log, .stats under mature_stats.txt.

| k | output | full native | free repairs | basic prefix | best prefix | paired gap above free, median / max | equal blocks |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | exact | 895 | 895 | 895 | 895 | 0 / 0 | 233 |
| 1 | overlap | 409 | 409 | 409 | 409 | 0 / 0 | 233 |
| 2 | exact | 8,209 | 2,028 | 2,043 | **2,028** | 0 / 2 | 212 |
| 2 | overlap | 3,850 | 1,472 | 1,487 | **1,473** | 0 / 42 | 201 |
| 4 | exact | 28,871 | 14,325 | 15,391 | **14,325** | 0 / 530 | 191 |
| 4 | overlap | 21,864 | 7,484 | 8,563 | **7,621** | 83 / 714 | 1 |

All medians separate across the same 233 large blocks, counts of store slots of lead. Exact for the specified admission order and hinge policy. Total *extra* stores on one pin for the square with exact output 1,241,814. Of these 95,687 are the scalar rank updates, the rest half-lines. This contrasts with 6,208,430 extra for the basic prefix, and over 70 million virtual visits. Against a strengthened lower bound requiring native lines to be admitted in the given order but allowing even permutation lines to update independently for free as part of ordinary half-line writes, the gap vanishes on **all** 233 for both square trials. At the fourth power the most expensive pairing of regimes still costs at most 26 additional initial slots above this relaxation. This was unexpected. The hard part of the spelling in these programs barely contributes to this schedule pressure, even though it occasionally costs a lot of actual work.

The proof condition in §189 is pointwise upon fixing r. With ordered ranks, add §190's individual demands. A relaxation using independent half-lines can simulate each paid scalar write by overwriting one half settling every ready pointer there. Hence the relaxation is indeed on the correct side. It need not itself be executable under the comparison requirement. All of this assumes the **final binding**. Supplying it may amount to knowing information for which a lot of actual construction is required. A breakthrough would need to alter this dependency as well.
