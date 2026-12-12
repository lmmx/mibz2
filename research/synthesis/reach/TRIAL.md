# How much does overlapping spelling actually buy?

12 December 2026. [Before the trial](PLAN.md) · [Formula](README.md)
· [Strip supply](spectrum.hpp) · [Repairs](rescue.hpp)
· [Block grid](trial.csv) · [Totals](totals.txt)

Use **encoded** letters in the 233 large blocks, 209,697,662 positions
altogether. Demand a universal 32-byte clock. In this grid k=24
gives the cheapest repaired store. It uses 15.2% less spelling
material than k=32 but needs another 1.31M breaks before repairs.
At k=16 the cost of literal repairs is large even by the lower
certificate. These are properties of the indicated choice of
origins. They give no lower bound against changing the origin
function, altering the search space of allowed intervals or using
the final answer as a donor.

## Buy the origins from rank intervals

The k-gram class at each F rank is given by its first byte and the
(k−1)-class at P of that rank, P the forward step. Equal first bytes
go to increasing ranks. Comparing adjacent pairs therefore gives
exact class boundaries for every k by induction. A positive
transition from a k-class to a k-class has multiplicity equal to
the size of one (k+1)-interval. At each common overlap of length
k−1, greedily pair predecessor and successor classes by decreasing
multiplicity, breaking ties in increasing rank order. Complete the
pairing with unused edges in rank order. Cut each remaining cycle
at its lowest numbered class. Each emitted strip consists of the
first bytes of its k-classes and a tail of k−1 bytes from the last
class. Once all classes are available nothing in this stage consults
the primary or the marked word. This constructor favours frequent
transitions. It can have extra cuts relative to an Euler construction.

Use dense P and rank classes here. Traverse one actual marked lap
to identify marks and record the reference word. A mark means
the chosen successor of the current class is absent or differs
from the next class. A chain of consecutive nonmarks needs only
one address, including a k−1 byte lookahead into the following
piece. The diagnostic uses full order at this point. In particular
the small count of exceptional intervals does not give an
algorithm to acquire their order.

## Two certificates for the missing spelling

Allow additional literal strips each assigned to **one** interval
of the word, without using equality elsewhere. Impose a hard
primary seam on the upper construction. The lower bound ignores
that additional constraint. The base supply allows only windows
ending at most k past the next mark, as in the placement theorem.

**Lower.** Take a sequence of marks b₀,…,bₘ, at least k apart,
with mW−(bₘ−b₀)≥k. Even if the marks are not greedy successors,
monotonicity gives T^(m+1)(b₀)≤bₘ+k. That violates the formula.
Some new interval must raise an end at one of the original starts
of this iteration. It must pay for at least k+1 bytes within
[b₀,bₘ+k] inclusive since every original step is at least k.
Thus disjoint such witnesses charge disjoint bytes, even if a
single purchase spans several witnesses. Restrict witnesses to
one physical lap. The greatest value of mW−(bₘ−b₀) ending at
mark b is max(0, W−b + max of a+value(a) over earlier a≤b−k).
A running maximum and one advancing pointer suffice. Take each
earliest finish attaining k, restart strictly after b+k.

**Upper.** Truncate ends at n. Work backwards with tentative y(n)=n.
At i with end t, y(i)=min(i,y(t)−W) is admissible if y(t)>i.
If it is not, find the first b>t with y(b)>i. It exists by i+W
since all later tentative values satisfy the required bound.
Add [i,b), merging touching or overlapping later purchases. If
this extends to a greater end c, then y(c)>i as that end came
from a later repair. Use the merged end for i. Leave intervening
tentative y values unchanged. At zero install [0,2W−1), coalescing
as before, which ensures y(0)=0. These provisional choices are
all available, so recomputing with the maximum available ends
can only increase y. Formally, final y is monotone by backwards
induction with the terminal cap. At each step it dominates the
provisional value since it dominates at the provisional successor
and the final end is no earlier. Repeat y by translation. The
terminal is a legal reset and y(n−1)=n−W forces a seam there
in the sense that the next scheduled start is n. The procedure
uses n≥2W−1. The search in this diagnostic may cost W per repair.

On each trial check the selector for all grid placements. Execute
the actual primary phase by two-W copies, including guards, and
compare every encoded byte. The repairs are paid in bytes but
materialized from the marked word. This is an upper certificate
given that word and a test of the geometry. It cannot serve as
a decoder implementation.

## Receipts

| k | Feasible blocks before repairs | Breaks, M | Base MB | Lower extra MB | Built extra MB | Total built MB |
|---:|---:|---:|---:|---:|---:|---:|
| 8 | 0 | 18.58 | 25.02 | 35.86 | 129.01 | 154.03 |
| 12 | 0 | 13.19 | 31.30 | 29.10 | 90.68 | 121.97 |
| 16 | 0 | 10.76 | 38.47 | 19.01 | 53.52 | 92.00 |
| 20 | 0 | 8.86 | 44.05 | 6.21 | 13.68 | 57.73 |
| 24 | 0 | 8.23 | 49.49 | .62 | .97 | 50.46 |
| 28 | 220 | 7.22 | 54.52 | .0024 | .021 | 54.55 |
| 31 | 233 | 7.12 | 58.39 | 0 | .015 | 58.40 |
| 32 | 233 | 6.92 | 59.52 | 0 | .015 | 59.53 |

MB decimal, excluding guards and origin instructions. Even at k=24
the marginal difference between this upper and lower is only
349,458 bytes. The much greater obligation is class acquisition
(32,209,616 classes), ordering and supplying the starts. A 32-bit
instruction per 32 delivered bytes would add another 26.2 MB.
The [two-scale reader](../validation/README.md) works on slightly
fewer, final bytes, takes two-byte instructions and skips the
blend. A different test is needed to price these tradeoffs together.

## Reproduce

With the [usual fixtures](../diagonal/replay.sh), from here

    inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
    g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt trial.cpp -o /tmp/trialreach
    /tmp/trialreach 2> small.log
    /tmp/trialreach /tmp/pin/blocks > trial.csv 2> full.log
    python3 sum.py > totals.txt

216,629 small cases include arbitrary columns with short marked
cycles. There we compare only within the finite emitted lap. It
can end part way through a short cycle. The 2,796 large cases
verify a full marked cycle. No RLE1, CRC or paid performance claim.
