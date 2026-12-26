# Round 7 · common terminals over F03

Positive net values mean projected time saved. Free and net are ×4 wall-ms. Removed and added are ×1 core-ms. Sensitivity stresses removed and added costs by 20% in opposite directions. The final column applies the central change to 124.627 ms (projected F03). All are paper estimates.

| ID | Proposal | Free | Removed | Added | Net | Sensitivity | New ms |
|---|---|---:|---:|---:|---:|---:|---:|
| X71 | Intersect every empty pair using two monotone gap iterators | 1.344 | 3.826 | 2.809 | +0.354 | -0.129 to +0.816 | 124.273 |
| X72 | Claim only overlaps sharing one or both ends on the full merge | 1.296 | 3.682 | 2.704 | +0.340 | -0.125 to +0.785 | 124.286 |
| C71 | Advance by end and close a run from the next known miss | 0.525 | 1.510 | 1.447 | +0.022 | -0.220 to +0.228 | 124.605 |
| C74 | Use a single packed end then width comparison for the run | 0.468 | 1.345 | 1.296 | +0.017 | -0.200 to +0.201 | 124.610 |
| C79 | Limit the new guide to complete spare space after 3s+3 cells | 0.518 | 1.487 | 1.447 | +0.014 | -0.228 to +0.218 | 124.613 |
| V75 | Split the first successor of the hit into a separate entry | 0.525 | 1.510 | 1.480 | +0.010 | -0.237 to +0.218 | 124.616 |
| C78 | Keep the first matched G and append that id directly on A | 0.558 | 1.603 | 1.575 | +0.010 | -0.253 to +0.231 | 124.617 |
| C76 | Order by start and width with no separate end calculation | 0.458 | 1.317 | 1.295 | +0.008 | -0.208 to +0.189 | 124.619 |
| V76 | Test a chained match before testing for an absent I | 0.525 | 1.510 | 1.519 | -0.004 | -0.256 to +0.208 | 124.630 |
| C75 | Advance by the other endpoint and infer width from the two starts | 0.483 | 1.388 | 1.406 | -0.007 | -0.240 to +0.188 | 124.634 |
| C77 | Restart the outer loop with a replay of its first miss | 0.525 | 1.510 | 1.534 | -0.010 | -0.264 to +0.203 | 124.637 |
| K71 | Apply a distance-scaled jump after a missed end test | 0.541 | 1.555 | 1.596 | -0.017 | -0.279 to +0.205 | 124.644 |
| V74 | Pack id and L ordinal, read X and width from the borrowed raw strip | 0.525 | 1.510 | 1.559 | -0.020 | -0.276 to +0.196 | 124.647 |
| V72 | Use high 12 bits of X for the ordinal difference and read width from G | 0.525 | 1.510 | 1.589 | -0.033 | -0.291 to +0.188 | 124.660 |
| V73 | Pack id and width into a three-word scatter and infer width after installation | 0.525 | 1.510 | 1.603 | -0.039 | -0.298 to +0.184 | 124.665 |
| V71 | Spend only one free header word per G and infer L ordinal from id | 0.525 | 1.510 | 1.606 | -0.040 | -0.299 to +0.183 | 124.667 |
| C72 | Emit or replace the current common I on each matching step | 0.525 | 1.510 | 1.675 | -0.069 | -0.334 to +0.164 | 124.695 |
| C73 | Keep a pending pair and test for it at every failed lookup | 0.525 | 1.510 | 1.691 | -0.075 | -0.342 to +0.160 | 124.702 |
| V77 | Branch to an update of the current C on each extension | 0.525 | 1.510 | 1.720 | -0.087 | -0.356 to +0.152 | 124.714 |
| K75 | Reserve the next linked G on a match in the long folded table | 0.616 | 1.769 | 1.994 | -0.094 | -0.407 to +0.184 | 124.720 |
| K74 | Use the next linked G instead of probing the short table during a run | 0.539 | 1.548 | 1.789 | -0.100 | -0.378 to +0.148 | 124.727 |
| A71 | Match occupied runs by end and trim both neighbouring gaps | 0.753 | 2.164 | 2.431 | -0.111 | -0.494 to +0.227 | 124.738 |
| A73 | Make a distance-scaled jump between occupied witnesses | 0.752 | 2.163 | 2.546 | -0.159 | -0.551 to +0.194 | 124.786 |
| A72 | Locate occupied runs by start with a pending previous I | 0.719 | 2.065 | 2.462 | -0.165 | -0.542 to +0.177 | 124.792 |
| K73 | Double the folded directory to reduce evictions | 0.524 | 1.506 | 2.020 | -0.214 | -0.507 to +0.067 | 124.840 |
| A77 | Accept a matched stretch only when both outside decisions agree | 0.610 | 1.754 | 2.281 | -0.219 | -0.555 to +0.097 | 124.846 |
| A78 | Delay each positive G until the last possible adjacent trim | 0.858 | 2.466 | 2.998 | -0.221 | -0.676 to +0.195 | 124.848 |
| A75 | Trade a larger folded occupied table for fewer residuals | 0.895 | 2.571 | 3.157 | -0.244 | -0.721 to +0.195 | 124.871 |
| A74 | Fold the end of an occupied stretch and test its physical successor | 0.781 | 2.245 | 2.833 | -0.245 | -0.667 to +0.149 | 124.871 |
| K72 | Find an exact gap in one of 2048 folded end positions | 0.394 | 1.131 | 1.785 | -0.272 | -0.515 to -0.029 | 124.899 |
| A79 | Delay G while advancing by the start of each occupied stretch | 0.818 | 2.352 | 3.048 | -0.290 | -0.739 to +0.134 | 124.916 |
| X76 | Claim every GI plus higher disjoint S against I | 1.755 | 5.004 | 5.728 | -0.301 | -1.195 to +0.495 | 124.928 |
| A76 | Catch up through every missed occupied stretch before testing | 0.990 | 2.846 | 3.894 | -0.436 | -0.998 to +0.104 | 125.063 |
| X75 | Claim every GI plus G against higher disjoint S | 1.482 | 4.222 | 5.454 | -0.513 | -1.318 to +0.245 | 125.139 |
| K76 | Allocate a full directory indexed by end divided by 16 | 0.694 | 1.993 | 3.765 | -0.738 | -1.217 to -0.258 | 125.364 |
| X79 | Use only the directly visible higher S against I, leaving GI | 0.331 | 0.952 | 3.348 | -0.998 | -1.356 to -0.640 | 125.624 |
| X78 | Skip a higher G against S during placement and leave all GI | 0.132 | 0.379 | 2.957 | -1.073 | -1.351 to -0.796 | 125.700 |
| X74 | Precontract both higher disjoint sides and all empty encounters | 1.893 | 5.401 | 8.373 | -1.237 | -2.384 to -0.090 | 125.864 |
| X73 | Also retire entire positive strips inside opposite gaps | 1.600 | 4.554 | 7.618 | -1.275 | -2.289 to -0.262 | 125.902 |
| X77 | Combine one-end alignment with both disjoint sides | 1.763 | 5.032 | 8.268 | -1.347 | -2.454 to -0.240 | 125.974 |
| X80 | Apply both disjoint one-empty rules without common literals | 0.463 | 1.330 | 6.074 | -1.975 | -2.591 to -1.358 | 126.601 |
