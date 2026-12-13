## A stronger test of interaction · 23:58 December 12 to 00:02 December 13

The per-word price in §224 can be lost by broadcasting a small set of nonlinear answers to many readers. To test whether the large sum must reflect *any* large joint complexity, try a Cartesian product in one real block. Take block 270, selected for the largest number (1,691) of controls. Plan the interval and switch sets by location and crossing degree before measuring any spans. This is a favourable case chosen after observing the input. Initial target for the binary dimension of joint work is **3.6 million**, about half of all output bits on this block.

Choose one inner atom [440010,710333) in the true decoded order, and only change switches whose heads are both strictly inside it. Keep only choices starting after relative bit 250000 of the body. Separately, change only switches whose heads are strictly outside it, and located in the first 110000 bits. Of each group retain 96 by iteratively removing the least interlaced, with ties in increasing control index order. Actual gap between the last changed bit on the early side and the first on the late side is 149,636 bits. See results/rect270.json. Answers are in the ordinary full file, all checks included.

Use two independent searches on the same stored body. Keep the actual CRC of the atom in the first, and of the full word with the atom unchanged in the second. Arbitrarily combine the two. Every combination is a legal body at the actual check. In the outer variable Y the whole fixed-length atom moves to a known origin T(Y). Its value W(X) in the inner variable X is independent. All other values depend only on Y. Here and below one-lap orders are required on both searches.

### Bilinear test

Use all functions of X alone and all functions of Y alone, constants and XORs with arbitrary global sharing, for free. Write $Z(X,Y)$ for the fixed-address output vector and $Z$ also for its polynomial in the position variable z over eight bit channels. The dimension of **joint bits** needed to express every Z affinely is exactly the rank of the set of mixed differences
$$
 R_{ij}=Z(i,j)+Z(i,0)+Z(0,j)+Z(0,0)
       =(z^{T_j}+z^{T_0})(W_i+W_0) .
$$
Indeed the kernel of mixed differencing consists of the free functions, by solving with row zero and column zero. The row and column ranks agree. This also lower bounds **all** bits produced by paid gates in an unrestricted fixed-position circuit with free linear gates and arbitrary separate inputs. Each paid gate can only add as many generators as its output width. This holds even with subsequent nonlinear gates, by including all of their outputs too.

To certify a large rank without forming the product, choose the largest observed T as reference. From the inner differences obtain leading pivot bit positions P by Gaussian elimination. Translate every pivot by every other 8T. All these leading positions are attainable in the span, since the second translate comes later. Distinct positions certify independent mixed differences. The argument does not count bytes with a particular provenance. Try to get much closer to the full rank using trailing positions or polynomial combinations.

**Counter-operation.** The same interaction can be expressed by a single address. The outside writer leaves a gap, and sends the inside writer the gap's origin in at most 20 bits. The inside writer can produce its bytes in order, independent of this origin. Both need access to appropriate fixed public information from the projection. Each byte is written exactly once. All checks still have to be verified in a decoding application. A store to a chosen destination creates the mixed dependence at the memory cells themselves. If the ability to write a stream at one communicated address is inexpensive, a high mixed rank refutes its conservation as arithmetic through that operation.
