# Round 3 · incremental on W1

Positive net values mean projected time saved. Free and net are ×4 wall-ms. Removed and added are ×1 core-ms. Sensitivity stresses removed and added costs by 20% in opposite directions. The final column applies the central change to 125.193 ms (projected W1). All are paper estimates.

| ID | Proposal | Free | Removed | Added | Net | Sensitivity | New ms |
|---|---|---:|---:|---:|---:|---:|---:|
| C1 | Signed epoch query plus sixteen-start LONG check | 1.090 | 3.131 | 1.967 | +0.405 | +0.050 to +0.760 | 124.788 |
| Q3 | Save the last left rank and sign after both endpoint tests | 0.606 | 1.742 | 0.980 | +0.265 | +0.075 to +0.454 | 124.928 |
| Q2 | Seek the existing epoch cuts then binary search | 0.606 | 1.742 | 0.999 | +0.258 | +0.068 to +0.449 | 124.935 |
| Q4 | Only test the last rank before carrying the lower bound | 0.606 | 1.742 | 1.003 | +0.257 | +0.066 to +0.448 | 124.936 |
| Q6 | Descend by index bits in selected queue segments | 0.606 | 1.742 | 1.003 | +0.257 | +0.066 to +0.448 | 124.936 |
| Q9 | Keep only a less-than bit and confirm the winner | 0.606 | 1.742 | 1.011 | +0.254 | +0.063 to +0.446 | 124.939 |
| Q10 | Directory of segment ids written during ordinary wire | 0.606 | 1.742 | 1.027 | +0.249 | +0.056 to +0.441 | 124.944 |
| B4 | Get all three letters via bands and delete J1 | 0.740 | 2.127 | 1.455 | +0.234 | -0.019 to +0.483 | 124.959 |
| B1 | Compare packed band endpoints directly against aaa | 0.606 | 1.742 | 1.081 | +0.230 | +0.033 to +0.426 | 124.963 |
| B2 | Save the ending band comparison and recover its equal suffix | 0.606 | 1.742 | 1.103 | +0.222 | +0.024 to +0.420 | 124.971 |
| Q8 | Read the words directly and delete the J1 map | 0.740 | 2.127 | 1.501 | +0.218 | -0.041 to +0.471 | 124.975 |
| Q1 | Search physical queue slices in order | 0.606 | 1.742 | 1.161 | +0.202 | -0.000 to +0.404 | 124.991 |
| Q7 | Guard each physical segment by J1 before any hop | 0.606 | 1.742 | 1.181 | +0.195 | -0.010 to +0.398 | 124.998 |
| Q5 | Carry the lower bound with no endpoint check | 0.606 | 1.742 | 1.184 | +0.194 | -0.012 to +0.398 | 124.999 |
| G1 | Reject with a single signed global lower bound | 0.606 | 1.742 | 1.198 | +0.189 | -0.019 to +0.394 | 125.004 |
| B3 | Clip packed band search by two epoch ordinals | 0.606 | 1.742 | 1.232 | +0.177 | -0.036 to +0.384 | 125.016 |
| S10 | Pre-hash and test sixteen starts on misses | 0.663 | 1.577 | 1.075 | +0.175 | -0.012 to +0.359 | 125.019 |
| S4 | Check sixteen quartet starts from four overlapping windows | 0.483 | 1.390 | 0.957 | +0.151 | -0.015 to +0.314 | 125.043 |
| F1 | Wire during seal only when the edge allocation fits | 1.099 | 2.805 | 2.483 | +0.112 | -0.306 to +0.480 | 125.081 |
| S6 | Pre-hash and copy with a quartet test in the same loop | 0.663 | 1.904 | 1.613 | +0.101 | -0.172 to +0.346 | 125.092 |
| S5 | Reduce four sixteen-start masks per back edge | 0.483 | 1.390 | 1.098 | +0.101 | -0.086 to +0.274 | 125.092 |
| G2 | Seek J2 once then one-sided J3 | 0.606 | 1.742 | 1.458 | +0.099 | -0.148 to +0.322 | 125.094 |
| G3 | Keep both J2 bounds and save the J3 upper search | 0.606 | 1.742 | 1.500 | +0.084 | -0.169 to +0.310 | 125.109 |
| S7 | Pre-hash then scan directly into a resized destination | 0.663 | 1.904 | 1.693 | +0.073 | -0.212 to +0.324 | 125.120 |
| F2 | Join wire and seal with disjoint high-water links | 1.099 | 3.101 | 2.898 | +0.071 | -0.415 to +0.488 | 125.122 |
| F5 | Drain direct from seal by whole chunk pieces | 1.099 | 3.101 | 2.909 | +0.067 | -0.420 to +0.485 | 125.126 |
| O5 | Search ordered bands using J2 and one-hop third tests | 0.606 | 1.742 | 1.566 | +0.061 | -0.202 to +0.291 | 125.132 |
| S3 | Test eight quartet starts with shifted u64 loads | 0.483 | 1.390 | 1.214 | +0.061 | -0.144 to +0.242 | 125.132 |
| G4 | Conditional moves on both boundaries of each global search | 0.442 | 0.479 | 0.328 | +0.053 | -0.004 to +0.109 | 125.140 |
| F6 | Unpack Band to three aligned u32 fields | 0.395 | 0.420 | 0.318 | +0.036 | -0.019 to +0.087 | 125.157 |
| S2 | Bypass empty tape and move literal mass into m | 0.165 | 0.266 | 0.174 | +0.032 | +0.001 to +0.063 | 125.161 |
| S1 | Hash tape and terminal before append | 0.179 | 0.187 | 0.096 | +0.032 | +0.012 to +0.052 | 125.161 |
| S9 | Populate interior hits at seal instead of emitting bands | 0.214 | 0.057 | 0.030 | +0.010 | +0.004 to +0.016 | 125.184 |
| F7 | Derive the compact band code from its nonliteral ordinal | 0.395 | 0.352 | 0.684 | -0.138 | -0.224 to -0.052 | 125.331 |
| F3 | Keep the live arena past raw triples | 1.099 | 3.101 | 3.676 | -0.239 | -0.803 to +0.272 | 125.432 |
| F4 | Loan strip backing after copying its triples | 1.099 | 3.101 | 3.676 | -0.239 | -0.804 to +0.272 | 125.432 |
| F8 | Build a fixed stride slab of bands beside the node buffer | 0.492 | 0.806 | 1.863 | -0.440 | -0.662 to -0.217 | 125.633 |
| S8 | Carry a quartet summary at every flat join | 0.483 | 1.390 | 6.909 | -2.297 | -2.988 to -1.607 | 127.491 |
| Q11 | Linearize the byte queues before the edit | 0.606 | 1.742 | 10.404 | -3.606 | -4.617 to -2.595 | 128.799 |
