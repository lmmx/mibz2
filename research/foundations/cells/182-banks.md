# Choosing an alphabet from the operation that will consume it · 21:20–21:22

The live byte of §181 has four column bits and three other bits. A physical grouping of the sixteen columns by bit 3 gives two sets A,B of eight each. Decode n using bits 3–6 of the byte as index into a **common** table of length sixteen, for both possible endpoint histories. The eight counts in one group now take a parallel shift, an AND, one PSHUFB and one sum or product. Column names can still vary with the history. Each column has a profile, the number of times each n occurs in its bank of eight entries.

For a given shape q we need x columns in A and y in B exactly when $x+y>0$ and $xA+yB\ge d_q$ (coordinatewise) with distinct places for all its requirements, i.e. all pairs of n and end depth, including one place for zero hits if applicable. This is also sufficient because the assignment in one state can be arbitrary within the count slots. The shape is a function of the column. For a fixed history and in any fixed order of shapes compute the minimum total B at each exact total A capped by eight. For each column count x only the smallest feasible y can ever be needed. This gives an exact tiny packing algorithm, applied separately under each history. It allows a single q to occupy several columns with fully identical **rows of subsequent answers**. This counting argument concerns cells at the output of every tile, including the full unrestricted set of entry states.

src/depthprice.hpp now extracted from depthprice.cpp. src/banks.hpp, src/banks.cpp, src/bankstats.py. results/banks.csv, results/banks.txt. Keep A the identity decode 0..7 throughout. Choose B.

| B profile (multiplicities for n from 0 to 7) | Lowered | Exceptions |
| --- | ---: | ---: |
| 13211000 | 30 | 43,340 |
| 14210000 | 14 | 42,331 |
| 13220000 | 36 | 44,060 |
| choose per book among these | 8 | 41,611 |
| free count table | 5 | 41,401 |

An easy first choice is just the middle B. On all three options a constant controller decodes n, and an irregular table on a fully decoupled lane recovers d.

### Compiling a different kind of response

Factor the action through the **first** completion and the remainder (§178). From every residual shape process a string of bits *only until a hit or a stop*. Composition remains byte-wide, even though we want to count and spell. Either end with a still-live shape in the low nibble, or set the high bit on stop or first completion and give its tag (first completion position, or stop before completion). If tile positions assigned in advance the tag need never be changed, even when the partial computation is used within a larger one. A high bit in the first answer clears the following shuffle. Carry the first answer then, else the second.

For every possible raw suffix v of length 0..6 make the complete answer Y(v) after one completion followed by v, including choice of *physical* byte (count, exit shape, depth) immediately for that book. There are just 127 of these, plus the case at root with the completion's actual last bit needed as history. For all sixteen incoming states at once, the relevant physical byte or the whole mask of hits are single shuffles of the first-response tags selecting among the seven suffixes of this particular raw window. A no-hit answer is already a choice of ongoing column with n=0. This lets us change the encoding of the other fields **without carrying any one of them through the product**. This differs from trying to combine their detailed encodings as an algebra. More generally, any information which becomes independent of a missing state at a common event can pass by this device.
