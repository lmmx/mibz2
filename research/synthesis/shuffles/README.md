# Move the observation, without an index for each row

12 December · [Question](STATE.md) · [Masks](field.hpp) · [Test](verify.cpp)
· [Totals](report.txt) · [Prior membership experiment](../placement-against-spelling/README.md)

A member need not yet have an identity when an observation is routed
to it. The following is an exact alternative to obtaining field phase
by stepping one row at a time or constructing distinguishing contexts.
All the masks can be produced by a constant number of sequential
streams per letter. The operation is implementable, but its physical
price is high. It exhibits precisely what the earlier count of
independent link gathers misses when packing.

The [alphabet census](census.txt) motivated the diagnostic. Of
10.85M singleton runs, 6.26M have a digit, 2.30M an uppercase
letter. Here and in the other experiments a wide run means original
width above 16. The actual phase experiment uses no such width test.
Its subject is the **encoded** cyclic grammar of the earlier study,
with dollar, eight hex digits, hyphen, four, hyphen, four, hyphen,
four, hyphen, twelve, either case per digit. A count on expanded
concatenated output can differ.

## Factor a partial permutation through its carrier order

Let U and V be any two known row lists in increasing physical order.
To move a subset from U through P=Ψ into V, include an edge i→j
precisely for i in U and j in V with F[i]=L[j]=c at the same
occurrence number in the full letter bucket. For a given c the
edges are monotone at **both** ends. Globally order the surviving
edges first by c then by occurrence. This is already the order of
their starts. Pull marked source bits into this stream by extracting
from their source words at a mask of the surviving starts. Deposit
into the targets in the same stream order. Within c this needs
only one nonempty mask per touched target machine word. Different
letters at the same target word use disjoint masks. Reversing the
construction, swapping extract and deposit, moves subsets through
the exact inverse. Empty bits outside the two domains are lost.

The masks are the order correspondence. No array of links by row
or occurrence-specific destination ranks is needed. Construct two
streams for each c, the source group of consecutive F occurrences
and the target group of consecutive L occurrences, where a missing
group is a sentinel. Rank matching is just zipping those streams.
In a second rank scan consume the source labels at L occurrences,
producing the target masks, which are concatenated by letter.
The implementation uses byte tapes, machine-word masks, and
32-bit compact word addresses and counts. It still reads the ports,
touches word-indexed memory and uses variable shifts.

## A path predicate instead of a field ID

Use four row groups according to the adjacent pair (L,F), with D
the dollar sign, H a hex digit and M the hyphen. They are DH, HH,
HM and MH. Starting with every DH, route to the next required group
at each of the 35 steps. The resulting bitsets are all the possible
prefixes. Apart from case there is no ambiguity in the group for
a given stage. A marked position has only one original predecessor
under P. Counts cannot rise. Save the **last** step where a loss
occurred. All sets beyond it are already exact. Pull its result
back through the earlier masks to remove false prefixes. If no
loss occurred there is no reverse pass. After this, every marked
bit is precisely an occurrence of the required phase of an actual
field. Conversion to original ranks can use another ordered scan.
Neither the finite block primary nor any presumed JSON syntax is
used to generate the masks. The predicate concerns cyclic rows.

## An apparent zero that is expensive

3,000 arbitrary and interrupted controls and 431 pinned columns
agree at **all 36 bitsets** with a dense independent test. The
116 held-out columns reproduce the original number of fields
106,394, 3,826,925 covered Open visits and 442,430 intervals of
membership, also per block. This uses the existing held-out split
for comparison. The rows had already been studied.

The held-out calculation uses no individual row-indexed gathers
to obtain the phase sets. But it builds 37,791,439 occurrence
ports at each side, 20,989,965 grouped rows and 2,678,966 mask
records of 16 bytes. It executes 34,168,440 extractions and
46,397,158 deposits, **21.05 mask operations per original visit**
even before charging their loads, concatenation and setup. Each
record still has an indexed word access. Only ten of the 116
blocks skip the reverse step. All 233 large blocks give 21.20.
This is an answer to the acquisition question in a restricted
link model, and a rejection of this realization for speed. There
is no case for calling it a free producer. No field spelling,
consumer, CRC or wall timing is credited.

## Reproduction

From here with [pinned fixtures](../diagonal/replay.sh)

    inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
    for t in census verify
    do
        g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt "$t.cpp" -o "/tmp/field-$t"
    done
    /tmp/field-census /tmp/pin/blocks > census.txt
    /tmp/field-verify > small.txt
    /tmp/field-verify /tmp/pin/blocks > fields.csv
    python3 report.py > report.txt
