# Round 8 · positive gap positions over X72

Positive net values mean projected time saved. Free and net are ×4 wall-ms. Removed and added are ×1 core-ms. Sensitivity stresses removed and added costs by 20% in opposite directions. The final column applies the central change to 124.585 ms (projected X72). All are paper estimates.

| ID | Proposal | Free | Removed | Added | Net | Sensitivity | New ms |
|---|---|---:|---:|---:|---:|---:|---:|
| H81 | Pack (p,width) beside the right endpoint in the high two-word guide | 0.570 | 1.583 | 0.902 | +0.237 | +0.064 to +0.410 | 124.348 |
| H83 | Put p in the low half and width in the high half of the second word | 0.570 | 1.583 | 0.907 | +0.235 | +0.062 to +0.409 | 124.350 |
| H82 | Keep left endpoint and pack p with width before the right comparison | 0.570 | 1.583 | 0.940 | +0.224 | +0.048 to +0.399 | 124.361 |
| H87 | Encode tentative G as one pair in the high grant and shadow the bottom cursor | 0.570 | 1.583 | 0.949 | +0.221 | +0.044 to +0.397 | 124.365 |
| H88 | Keep two-word G and publish negative low halves directly at birth | 0.593 | 1.651 | 1.018 | +0.220 | +0.034 to +0.406 | 124.365 |
| K84 | Put a bare ordinal in each spare word and read both neighbouring strips | 0.572 | 1.588 | 0.959 | +0.219 | +0.042 to +0.396 | 124.366 |
| T88 | Drive F by a verified leading G and one poison at exhaustion | 0.555 | 1.539 | 0.920 | +0.215 | +0.044 to +0.387 | 124.370 |
| K81 | Use a single (p,width) word in the spare header and read X at p | 0.572 | 1.589 | 0.972 | +0.215 | +0.036 to +0.393 | 124.370 |
| T85 | Carry both ends and a delayed full link formed by ordinal stride | 0.555 | 1.539 | 0.932 | +0.211 | +0.039 to +0.383 | 124.374 |
| T82 | Form the complete positive A link with the two raw ends | 0.555 | 1.539 | 0.933 | +0.211 | +0.039 to +0.383 | 124.374 |
| K83 | Pre-scale by three in the ordinal field and recover p only on insertion | 0.572 | 1.589 | 0.993 | +0.207 | +0.028 to +0.387 | 124.378 |
| K87 | Use an ordinal plus width and read X by a proven disjoint range | 0.572 | 1.589 | 0.998 | +0.205 | +0.025 to +0.385 | 124.380 |
| K82 | Use that one word at the high end of the grant with a real trailing entry | 0.572 | 1.589 | 1.002 | +0.204 | +0.024 to +0.384 | 124.381 |
| T81 | Always write both raw ends and the preceding ordinal | 0.555 | 1.539 | 0.957 | +0.203 | +0.029 to +0.376 | 124.382 |
| T83 | Align each new G to one arena cell with ready A link and saved p | 0.555 | 1.539 | 0.983 | +0.194 | +0.018 to +0.369 | 124.392 |
| T86 | Reuse first positive link words as provisional predecessors on A | 0.562 | 1.560 | 1.006 | +0.193 | +0.014 to +0.371 | 124.392 |
| K86 | Share one X load with a deferred predecessor atom read on a real G | 0.599 | 1.666 | 1.146 | +0.181 | -0.017 to +0.377 | 124.404 |
| M64 | Mark every nonempty G in a 64-ordinal mask | 0.587 | 1.632 | 1.120 | +0.178 | -0.016 to +0.370 | 124.407 |
| T87 | Keep the three-word G guide split into two ends and a parallel link | 0.555 | 1.539 | 1.033 | +0.176 | -0.003 to +0.355 | 124.409 |
| K85 | Store two u16 ordinals per word and read the two raw ends again | 0.580 | 1.612 | 1.109 | +0.175 | -0.017 to +0.364 | 124.410 |
| K88 | Write the ordinal and width directly into two adjacent half-columns | 0.572 | 1.589 | 1.098 | +0.171 | -0.019 to +0.358 | 124.414 |
| H84 | Keep the absolute right endpoint with a 12-bit ordinal advance | 0.570 | 1.583 | 1.099 | +0.169 | -0.022 to +0.355 | 124.417 |
| M82 | Carry only a zero mask and select the next unmarked ordinal | 0.587 | 1.632 | 1.165 | +0.162 | -0.039 to +0.357 | 124.423 |
| M81 | Read the masks in the reverse bit direction to use count-leading-zeros | 0.587 | 1.632 | 1.201 | +0.150 | -0.056 to +0.347 | 124.435 |
| M32 | Mark every nonempty G in a 32-ordinal mask | 0.587 | 1.632 | 1.206 | +0.148 | -0.059 to +0.346 | 124.437 |
| R81 | Borrow every L interval on demand but install S early | 0.587 | 1.633 | 1.226 | +0.142 | -0.068 to +0.341 | 124.443 |
| R84 | Unroll two adjacent forward X comparisons and retain the next start | 0.587 | 1.633 | 1.238 | +0.137 | -0.075 to +0.337 | 124.448 |
| R82 | On each advance also install the next A link and both S fields | 0.780 | 2.187 | 1.817 | +0.129 | -0.179 to +0.407 | 124.456 |
| H85 | Save 8-bit common advances and escape exceptional widths and ordinals | 0.552 | 1.531 | 1.163 | +0.128 | -0.071 to +0.316 | 124.457 |
| R86 | Determine the next raw G by skipping a whole adjacent S stretch | 0.587 | 1.633 | 1.304 | +0.115 | -0.107 to +0.319 | 124.471 |
| M16 | Mark every nonempty G in a 16-ordinal mask | 0.587 | 1.632 | 1.347 | +0.099 | -0.129 to +0.307 | 124.486 |
| R83 | Prepare the atom and width early and issue only A at the G advance | 0.766 | 2.148 | 1.887 | +0.091 | -0.227 to +0.371 | 124.494 |
| R85 | Consume the full S position from the borrowed stream via a cold skip loop | 0.780 | 2.187 | 1.927 | +0.091 | -0.234 to +0.377 | 124.495 |
| M83 | Retain first and last positive bits within groups of 16 | 0.587 | 1.632 | 1.377 | +0.089 | -0.144 to +0.298 | 124.496 |
| H86 | Issue adjacent endpoint pairs only when a positive G survives L | 0.570 | 1.583 | 1.376 | +0.072 | -0.160 to +0.278 | 124.513 |
| T84 | Give every positive G a full slot but keep the conditional L write | 0.555 | 1.539 | 1.418 | +0.042 | -0.196 to +0.248 | 124.543 |
