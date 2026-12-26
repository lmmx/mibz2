# Round 5 · terminal order over Q3

Positive net values mean projected time saved. Free and net are ×4 wall-ms. Removed and added are ×1 core-ms. Sensitivity stresses removed and added costs by 20% in opposite directions. The final column applies the central change to 124.928 ms (projected Q3). All are paper estimates.

| ID | Proposal | Free | Removed | Added | Net | Sensitivity | New ms |
|---|---|---:|---:|---:|---:|---:|---:|
| D04 | Reuse moved terminal cells for all physical parts | 3.540 | 10.174 | 9.470 | +0.245 | -1.343 to +1.612 | 124.684 |
| D05 | Move nodes only when initialized growth fits the old capacity | 3.540 | 7.951 | 7.455 | +0.173 | -1.076 to +1.245 | 124.756 |
| D02 | Stamp 8 B after tape and interleave 32 low and high halves | 3.540 | 10.174 | 9.727 | +0.155 | -1.471 to +1.540 | 124.773 |
| Y01 | Assign a physical prefix to every nonempty queue chunk before sealing | 3.540 | 10.174 | 9.773 | +0.139 | -1.494 to +1.527 | 124.789 |
| D12 | Start the second bottom cursor at the original midpoint cut | 3.540 | 10.174 | 9.805 | +0.128 | -1.510 to +1.518 | 124.800 |
| D03 | Stamp 12 B with separate address, header and link | 3.540 | 10.174 | 9.818 | +0.124 | -1.516 to +1.515 | 124.805 |
| D11 | Preserve both terminal links and fill from both ends | 3.540 | 10.174 | 9.827 | +0.121 | -1.521 to +1.513 | 124.808 |
| Y03 | Use per-byte queue division for physical position at bottom | 3.540 | 10.174 | 9.914 | +0.090 | -1.564 to +1.488 | 124.838 |
| D08 | Chain pending RLE edits through the descriptor high half | 3.540 | 10.174 | 9.939 | +0.082 | -1.577 to +1.481 | 124.847 |
| D07 | Mark only suffix and quartet destinations on insertion | 3.540 | 10.174 | 9.946 | +0.079 | -1.580 to +1.479 | 124.849 |
| D06 | Encode ready high bits for 32-wide zero extension and OR | 3.540 | 10.174 | 9.952 | +0.077 | -1.583 to +1.478 | 124.851 |
| Y05 | Split the outer seal loop at physical boundaries | 3.540 | 10.174 | 10.009 | +0.057 | -1.612 to +1.462 | 124.871 |
| Y04 | Store only homogeneous heads by terminal and suffixes in a flat array | 3.540 | 10.174 | 10.041 | +0.046 | -1.628 to +1.453 | 124.882 |
| Y02 | Seal the first address only, refill from the byte id on bottom | 3.540 | 10.174 | 10.079 | +0.033 | -1.647 to +1.442 | 124.895 |
| D10 | Borrow the raw strip vector after its last read | 3.540 | 10.174 | 10.109 | +0.022 | -1.662 to +1.434 | 124.906 |
| Y12 | Use 64 ranks above a guaranteed in-chunk minimum length | 3.540 | 10.174 | 10.123 | +0.018 | -1.669 to +1.430 | 124.911 |
| D09 | Give every terminal a contiguous ordinal and put cuts on a side chain | 3.540 | 10.174 | 10.130 | +0.015 | -1.672 to +1.428 | 124.913 |
| Y10 | Record queue offsets in F with a second epoch-only cursor on bottom | 3.540 | 10.174 | 10.138 | +0.012 | -1.676 to +1.426 | 124.916 |
| V55 | Turn cursor transfer into a single bias plus stop | 0.278 | 0.367 | 0.341 | +0.009 | -0.048 to +0.058 | 124.919 |
| V52 | Refill before using the existing callback at aligned cuts only | 0.774 | 0.343 | 0.319 | +0.008 | -0.045 to +0.054 | 124.920 |
| V57 | Spillless refill from a compact cut table before each byte | 0.095 | 0.166 | 0.223 | -0.024 | -0.056 to +0.007 | 124.952 |
| Y09 | Store code differences relative to the first nonliteral in each byte | 3.540 | 10.174 | 10.240 | -0.027 | -1.727 to +1.398 | 124.956 |
| V58 | Defer crossed bands to a dense tail of source-addressed work | 0.774 | 2.223 | 2.369 | -0.061 | -0.443 to +0.269 | 124.989 |
| Y08 | Gather eight successive records and wire in a second local loop | 3.540 | 10.174 | 10.388 | -0.089 | -1.801 to +1.356 | 125.018 |
| V54 | Clone one physical chunk boundary to absorb tiny crossings | 0.774 | 0.282 | 0.511 | -0.095 | -0.161 to -0.029 | 125.023 |
| V53 | Generate an extended chunk slice for short aligned overreads | 0.370 | 0.036 | 0.290 | -0.106 | -0.133 to -0.079 | 125.034 |
| D01 | Stamp 8 B after tape and widen 16 with OR | 3.540 | 10.174 | 10.481 | -0.128 | -1.848 to +1.330 | 125.056 |
| V51 | Emit an AVX-callable Band for each physical subspan | 0.774 | 2.223 | 2.679 | -0.190 | -0.598 to +0.182 | 125.118 |
| Y06 | Resolve rare destination tags by sparse prefix lengths | 3.540 | 10.174 | 10.688 | -0.214 | -1.951 to +1.273 | 125.142 |
| Y07 | Pre-expand sealed physical spans to a linked list of 32-rank steps | 3.540 | 10.174 | 10.996 | -0.343 | -2.105 to +1.187 | 125.271 |
| V56 | Issue short-safe writes only in F before a wide untouched neighbour | 0.296 | 0.342 | 1.319 | -0.407 | -0.545 to -0.269 | 125.335 |
| Y11 | Bucket complete groups by length and keep short tails ordered | 3.540 | 10.174 | 11.162 | -0.411 | -2.188 to +1.141 | 125.340 |
