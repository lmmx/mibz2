# Three positions are enough · 22:41–22:43

A different proof reaches the lower bound from §206 on the **same scale**. Use W=32, b=25, p=21, h=7, so q=11, t=21, K=1, R=3. The whole address is a colour, no ordinal. The columns in the spelling relation are now three base-128 digits. Given the labels, each address is exactly the concatenation of three consecutive controls XOR a known 21-bit pattern. A placement is an instruction to take one subword from each of m *different specified translates* of the length-three windows of a tape, and get no repeat. This resembles a de Bruijn question with a varying displacement field. The label is recovered from the first two addresses and a free 11-bit payload per edge.

**Theorem.** For every prescribed displacement pattern on a cyclic sequence of length
$$
          m\le\left\lfloor\frac4{27}\,128^3\right\rfloor=310689
$$
there is a valid placement. This includes all 431 programmes, where the maximum is **309,732**. No local assumption such as low-order entropy or absence of repeats. Here a displacement pattern can even be arbitrary per *whole* triple, covering more cases than the label recurrence. This is a sufficient condition. A few more addresses might be possible.

Take alphabet size a=128. First assume m≥6. For any interval I of control sites let $G(I)$ count the strings there for which all the triples wholly in I give distinct translated addresses. Treat intervals as linear, even at length m if the crossing triples are deliberately omitted. For either end e,
$$
              G(I)\ge zG(I\setminus e),\qquad z=2a/3.
$$
Induct on length. There are $aG(I\setminus e)$ candidate extensions. At most one *new* complete triple A is made. For a collision between this triple and some other B, erase A. The remainder is still a valid linear string. For each B the removed three symbols are uniquely determined. Indeed the equality prescribes a bijection between digits at each pair of corresponding positions. When overlapping, recover from the end of B outside A in order towards the other end. Thus at most $mG(I\setminus A)$ extensions fail. Induction gives $G(I\setminus e)\ge z^2G(I\setminus A)$. Use $a-m/z^2\ge z$. No assumption about the values of the displacements occurs.

To close the cycle, append a final symbol to a linear segment of length m−1. At most **three** new triples A can cause a collision. Erasing the chosen A leaves a linear interval of length m−3 inside the old one. Extend at one or both ends as necessary, giving the same factor $z^2$. Recovery of the erased triple still works because with m≥6 a different triple cannot overlap it in both directions. Thus the number of good closures is at least
$$
               (a-3m/z^2)G(I\setminus e)>0.
$$
The last inequality is strict since 27 does not divide $128^3$. At m<6, a union bound on equalities of just one digit at distinct sites already suffices ($\binom m2<a$).

The lower bound for R=2 in §206 applies at $m\ge 32770$. The three-site construction therefore attains the minimum possible radius under that local equation requirement at these lengths on a single lap. It does not find the correct controls by strictly local operations. They need to be chosen jointly. Any number of rotating lanes can access this **same** placement if we keep the name relation chronological, and put the target address K steps later in the cell. Now the high 11 bits of the cell are the payload for this step, while the next chronological *address* needed for the remaining label bits comes from a different lane. At the last position in a group it is lane zero's newly loaded address. One mask and no other access.

Related initial screen. src/colour_tight.cpp in the powered relation of §201, not the ordinary-lap representation of this proof. At h=6,p=19 (radius three), square, the simple seed-change rule repairs all 9,502,573 excesses. At h=7,p=19, it leaves 94 excesses in 76 blocks after 163,781,966 candidate trials. Both at p=20 succeed, with 5,286,013 and 25,692,484 candidate trials respectively. Thus the physical challenge is plainly present even at this theoretical threshold. A theorem concerning existence is far weaker than an economical source.
