# Round 9 · B from stable positions

Positive net values mean projected time saved. Free and net are ×4 wall-ms. Removed and added are ×1 core-ms. Sensitivity stresses removed and added costs by 20% in opposite directions. The final column applies the central change to 124.348 ms (projected H81). All are paper estimates.

| ID | Proposal | Free | Removed | Added | Net | Sensitivity | New ms |
|---|---|---:|---:|---:|---:|---:|---:|
| V91 | F names, positive I pairs in per-byte slices and the F01 projection view | 0.801 | 2.303 | 1.526 | +0.270 | +0.004 to +0.537 | 124.078 |
| V92 | F names, mark the first empty I slot as a forward jump | 0.801 | 2.302 | 1.528 | +0.270 | +0.003 to +0.536 | 124.079 |
| V95 | F names and split the first I out of each byte range | 0.801 | 2.303 | 1.532 | +0.268 | +0.001 to +0.535 | 124.080 |
| V93 | F names with an explicit next address per I ticket | 0.796 | 2.288 | 1.543 | +0.259 | -0.009 to +0.526 | 124.089 |
| V96 | F names and use the image cursor as the byte head when opening a gap slice | 0.801 | 2.303 | 1.561 | +0.258 | -0.013 to +0.527 | 124.090 |
| V98 | F names, transfer a packed width and delay the previous complete S | 0.801 | 2.303 | 1.567 | +0.256 | -0.016 to +0.525 | 124.092 |
| V97 | F names and pack the positive cursor with the strip count | 0.801 | 2.303 | 1.568 | +0.256 | -0.016 to +0.525 | 124.093 |
| V99 | F names and run an I cursor to a sentinel after each byte | 0.801 | 2.302 | 1.568 | +0.255 | -0.017 to +0.525 | 124.093 |
| W97 | Use the high half of an I ticket as a delta into the image | 0.801 | 2.303 | 1.608 | +0.242 | -0.036 to +0.514 | 124.106 |
| W94 | F names, per-byte mask words into the free F01 image suffix | 0.801 | 2.303 | 1.637 | +0.232 | -0.051 to +0.506 | 124.117 |
| W96 | Compact nonzero I in reverse byte slices above a two-word image | 0.801 | 2.303 | 1.726 | +0.201 | -0.095 to +0.481 | 124.148 |
| M97 | Keep the L name and a single packed pending B link per byte | 0.791 | 2.274 | 1.707 | +0.197 | -0.096 to +0.474 | 124.151 |
| M94 | L names, append the last id to the positive I record at the seam | 0.791 | 2.273 | 1.730 | +0.189 | -0.107 to +0.468 | 124.159 |
| M91 | L names, B tails per byte and pairs with the next strip id | 0.791 | 2.274 | 1.731 | +0.189 | -0.107 to +0.468 | 124.159 |
| M99 | Keep L names and defer the first I until merging the byte queue | 0.791 | 2.274 | 1.737 | +0.187 | -0.110 to +0.466 | 124.161 |
| M92 | L names and full B neighbour tickets from a pending id per byte | 0.785 | 2.257 | 1.724 | +0.185 | -0.110 to +0.462 | 124.163 |
| V94 | F names with I ordinals beside a full F03 image | 0.769 | 2.211 | 1.689 | +0.181 | -0.108 to +0.453 | 124.167 |
| M98 | Keep L names, emit B through per-byte triples of full words | 0.785 | 2.257 | 1.746 | +0.178 | -0.121 to +0.456 | 124.171 |
| M93 | L names and B predecessor patches as two masked stores per S | 0.791 | 2.274 | 1.808 | +0.162 | -0.146 to +0.446 | 124.186 |
| W93 | F names and stable rank-change bits in 64-entry groups | 0.769 | 2.211 | 1.781 | +0.150 | -0.153 to +0.427 | 124.199 |
| W92 | F names and stable rank-change bits in 32-entry groups | 0.769 | 2.211 | 1.821 | +0.136 | -0.173 to +0.416 | 124.213 |
| W95 | F names, set one byte flag per positive I and select by groups of eight | 0.801 | 2.303 | 1.924 | +0.132 | -0.194 to +0.426 | 124.216 |
| W91 | F names and stable rank-change bits in 16-entry groups | 0.769 | 2.211 | 1.904 | +0.107 | -0.215 to +0.393 | 124.242 |
| M96 | L names with the I width stored beside its F ordinal | 0.758 | 2.179 | 1.898 | +0.098 | -0.223 to +0.382 | 124.251 |
| M95 | L names, keep the complete image and use gap ordinal alone | 0.758 | 2.179 | 1.914 | +0.092 | -0.230 to +0.377 | 124.256 |
| U91 | Name S by F, delay only A, keep rank plus three fields | 0.360 | 1.036 | 0.821 | +0.075 | -0.065 to +0.204 | 124.274 |
| U97 | Carry absolute Y and packed L index in three words and splice I with the ordinal | 0.374 | 1.075 | 0.860 | +0.075 | -0.072 to +0.209 | 124.274 |
| U99 | F ordinals plus the previous A name in the high half of the delayed link | 0.360 | 1.036 | 0.845 | +0.067 | -0.077 to +0.197 | 124.282 |
| U94 | Write absolute Y on L and use the difference of adjacent rank fields for I | 0.360 | 1.036 | 0.846 | +0.066 | -0.078 to +0.197 | 124.282 |
| U92 | Write the previous A cell as a complete quad when the next L ordinal arrives | 0.360 | 1.036 | 0.876 | +0.056 | -0.093 to +0.189 | 124.293 |
| U96 | Use F ordinals and store the two A neighbours separately in the old G slice | 0.360 | 1.036 | 0.899 | +0.048 | -0.104 to +0.182 | 124.301 |
| U93 | Name S by F and pack original width with its L position in the two-word image | 0.387 | 1.113 | 0.985 | +0.045 | -0.121 to +0.191 | 124.304 |
| W99 | Use a single packed width for every S and load repeated ranks at F | 0.374 | 1.075 | 0.970 | +0.036 | -0.127 to +0.179 | 124.312 |
| W98 | Store provisional Y at every F slot and find the next nonempty gap by linear test | 0.360 | 1.036 | 0.934 | +0.035 | -0.122 to +0.172 | 124.313 |
| U95 | Close every B chain from byte-local predecessors and replay the unchanged image | 0.353 | 1.016 | 1.016 | -0.000 | -0.169 to +0.141 | 124.348 |
| U98 | Build both original B neighbours immediately using the last id in each byte | 0.353 | 1.016 | 1.066 | -0.021 | -0.194 to +0.127 | 124.369 |
