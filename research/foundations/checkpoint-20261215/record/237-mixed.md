# Which observations can forget their own history?

11:27–11:31. Return to the ordinary streams of §§232–233. M=2^h. Number lanes a=Jx in the programmable segment. Use their unrotated coordinates. Switch layer d, 0≤d<h, flips bit d by a table
$$
 B_d(p,u),\qquad p=y_{<d},\quad u=a_{>d}.
$$
Its input has untouched suffix a starting at d and already emitted prefix y. The lane indexed by (p,a_{≥d}) occurs exactly once. The output y is the permutation of lanes. All hM/2 controls are independent, at fixed locations up to affine recoding. Every ordinary **output bit** is affine in the y's at fixed positions: the shears are linear, the reversed inverse emits the fixed known target, and no RLE1 ambiguity occurs. All y bits are included. Consequently the following is about the bytes of that family, not an instrumented trace. Work over GF(2), quotient out constants.

## Exactly k layers of access

Let a readout be any fixed parity of output bits whose value is determined by just k specified layers of controls, with no restriction on the cost on those layers. Choose different sets of layers for different readouts. The dimension of the span of **all** these readouts is
$$
                k M - 2^k + 1,\quad 1\le k\le h .
$$
In particular even a subsequent unrestricted computation cannot in general recover the answer from them if k<h.

Proof. Start with one output coordinate d, weighted across inputs by w(a). If it must ignore the first s layers with s≤d, it suffices and is necessary that w be constant as the low s bits vary with the others fixed. Sufficiency is that all mixed addresses (p,a_{≥s}) occur exactly once at s. For necessity take any omitted layer j<d, setting every other earlier control to zero for the moment. Flip one switch of j. Two inputs differing at j exchange arrival addresses. Test with the difference made by changing a single d-switch on just one of those addresses. The partner sharing that d-switch differs at d, so was untouched by the j-flip. The two weights must coincide. Now allow layers before j to flip arbitrary fixed subsets of the low j coordinates independently on the two faces a_j=0 and a_j=1. All pairs with the same high bits and opposite bit j can be tested. Equality is transitive, giving constancy in the low j+1 bits. Thus the largest omitted j before d suffices. For constancy of the observation for *all* d-controls the analogous argument instead pairs both faces of bit d with arbitrary lower bits, giving exactly constancy of w in its low d+1 bits. Such a weighted sum is indeed constant as each such fibre has half ones.

For a sum over d, eliminate its largest layer first. If d itself is omitted its contribution has to be constant by the d-switch test. Otherwise the mixed j,d differences isolate this highest contribution, giving the same condition and allowing subtraction of that whole readout. Repeat. This proves directness modulo constants, even when disjoint layer sets can be chosen. With k layers at best retain d and its preceding k−1 layers. For d one has M/2^max(0,d+1−k) weights minus M/2^(d+1) constants. Summation gives the formula. For k<h take the last layer with all earlier layers zero. Interchanging the locations of a single 1 between entries 0 and 1 leaves every permitted readout identical, despite different full answers. The loss is not just a dimension count.

## Paying in degree instead

Now take a linear form of the *source* switches, allowing an arbitrary Boolean polynomial of degree r in the fixed output coordinates to represent it. For each d,u view the coefficients v(p) in the form as a Boolean function on d bits. Exact minimum degree of a nonconstant form is
$$
                 1+\max_{d,u:v\ne0} \deg v .
$$
Sufficiency. Sum v(y_{<d}) times y_d over a with a_d=0 and the chosen suffix u. This reads precisely the mixed-coordinate marginal. For necessity set later tables to zero and make all earlier layers uniform translations by the bits of X. Replace B_d(p,u) by the independent variables C(p XOR X,u). Now **every ordinary output bit is affine in X,C**. The coefficient of a single C(j,u) in the desired function is v(j XOR X), so its degree cannot exceed r−1. Other terms in this test are independent of C. This works for each d separately even when other layers occur in the linear form. The exact dimension is therefore
$$
  \sum_{d=0}^{h-1} 2^{h-1-d} \sum_{i=0}^{r-1}\binom di.
$$
These are low-degree Reed–Muller spaces, obtained directly from changing coordinates. For h=11, of 11,264 source bits 2,047 independent forms survive at degree 1, 10,390 at degree 6 and 11,263 at degree 10. One last form takes degree 11. An exact address read indexed by y-prefix can cross every degree in one operation. The formula is no instruction count. It predicts a precise failure of the idea of enough cheap fixed marginals and suggests an address or a masked selection as the way out. For an arbitrary word lookup, the degree charge is misleading.

Executable test pitting the closed forms against the full truth tables on h=1,2,3: python3 -B src/contacts.py, results/contacts.txt. It also reconstructs every switch from mixed marginals. r and k control different experiments. The restriction to source-linear observations in the second argument is substantive.
