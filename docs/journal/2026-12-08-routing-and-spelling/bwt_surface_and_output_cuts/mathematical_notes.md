# Endpoint cycles, observed weights and sparse output cuts

## The suspension profile

Use the standard interval suspension of the maximal equally labelled runs in a cyclic BWT. Assume at least two occurring letters and one LF orbit. Let p take a top run index (in L) to its position in stable letter order, with p(0)=0 and p(r+1)=r+1. The endpoint permutation is tau(i)=p^{-1}(p(i)+1)-1 on 0,…,r.

If run i is followed by another run of its own letter in stable order, tau(i)>i because these two runs are nonadjacent in L. Both exterior edges strictly increase, since a minimum letter at the first row, or a maximum at the last, would give an LF fixed point. Every cycle therefore uses one of the q−1 joins between adjacent letter buckets. Its angle divided by 2π is the number of its interior vertices (exclude 0 and r). Its order is one less. A degree-zero endpoint class is a regular marked point.

Cutting all bucket joins leaves increasing chains. A left-to-right scan accumulates their interior-vertex counts with one pending path per letter. Joining the paths in alphabet order produces the marked profile. The proof also gives a sharp family with genuine zeros. Start with z=(1,2,…,q−1,0) and form the column z₁ followed, for i=1,…,q−1, by z_{i+1},z_i,z_{i+1}. The base rotation has a regular mark at every interior cut. Replacing adjacent runs u,v with u,v,u,v inserts two interior vertices in the cycle of their cut. The resulting q−1 endpoint cycles have order two. In the unit-width column, n=3q−2, the LF orbit visits 0,2,3,5,6,…,n−2,n−1 and then 1,4,…,n−3,0.

## The boundary on letter weights

Let C(i) be the cycle containing endpoint i and b_C(i)=1_C(i)−1_C(i−1) the boundary operator coefficient for run i. In each letter bucket the contributions to the boundary of a letter-constant cochain cancel between consecutive runs. The column of the boundary map for letter a is the unit vector for the cycle of its last right end minus the unit vector for the cycle of its first left end. In alphabet order these are successive edges of one walk that visits every endpoint cycle. The restriction of the boundary map to letter weights therefore has rank κ−1.

Splitting a band and its image at matching offsets inserts one regular marked point, a fixed endpoint of the new endpoint permutation. Its boundary coordinate is w_left−w_right. Once every internal row gap has been marked, the number of nonzero new boundary coordinates of a realised weight function is exactly the number of additional weighted run boundaries. Minimising this support over an allowed potential family gives the best count in that flat representation, with any costs of acquiring and storing the potential charged separately.

## Acquisition when one homogeneous run is very long

The quartet algorithm in sparse_counts works in the number of quartet occurrences. An alternative bound for a single LF orbit uses H, the number of long cyclic homogeneous blocks, and m prescribed BWT rows. In the interval I(x⁴), the rows with L different from x mark starts of long x-blocks. Rows in I(x⁴) outside I(x⁵) start their final four bytes. Advancing the latter four times gives the first position following each block. For fixed x the difference consists of at most two intervals. A joint scan of the disjoint quartet intervals with L-runs reports all starts in O(r+H) after interval construction. Unary cyclic text is handled directly.

Mark the endpoints and the prescribed rows. The marked-orbit algorithm of Tomohiro I and Dominik Köppl supplies physical text coordinates in O((r+H+m) log² n) time and O(r+H+m) words. Sort endpoint positions and split at the physical primary seam. A long x-block starts either pending a count or with its first x literal. Counts occur at offsets 0 or 4 respectively, then every five bytes. A short intervening block has length at most three and leaves a nonpending state. When its first byte is consumed as the pending count from the preceding block, include that byte's weight explicitly. These rules give prefix output lengths for every prescribed row within the same bound, even when there are linearly many quartet occurrences. This concerns output coordinates for named rows. The timing report instead locates nine rows by their target decoded offsets, using the sparse quartet implementation and weighted grammar descent.

Reference for marked orbits: https://arxiv.org/html/2612.07135v1 (Lemmas 14 and 21).
