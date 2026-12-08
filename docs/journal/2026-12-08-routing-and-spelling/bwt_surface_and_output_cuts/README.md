# BWT suspension strata and exact RLE1 output cuts

The six directories contain independent checks and per-block measurements for the 233 full MONODROMY Wikidata blocks. Each census uses the twelve archived compressed windows and has reproduction instructions in its own README. The window manifest is included. The benchmark selection contains 209,697,662 encoded rows and 15,141,602 BWT runs.

| Directory | Result |
| --- | --- |
| strata | Computes all cone orders from a streaming run header and checks Veech's endpoint cycles directly. Includes the sharp family with one genuine order-two zero per alphabet join. |
| peripheral | Computes the endpoint boundary of the acquired band weight and of the constant time cochain. Includes the integer signatures and marked orders for each block. |
| sparse_counts | Finds every RLE1 count using backward-search intervals of four equal bytes and short forward moves from those intervals. Includes synthetic tests of adjacent candidates, physical seams and extra weighted boundaries. |
| gauge | Checks the two-macro RLE1 witness with identical LF geometry and different residual weights. Includes the first-disagreement test and the count of byte 0x01. |
| grammar | Verifies entry-case partitions, locates exceptional increments in the grammar and checks nine output cuts per block against a direct walk. |
| cuts | Verifies and times acquisition of scalar run weights and nine weighted output cuts. See this directory for the controls and timed inputs. |

The main structural results are for a single LF cycle with a specified primary row. Count rows and literal rows include physically anchored bzip2 RLE1 semantics, including counts of value one. The topology uses the standard interval suspension and counts marked regular points explicitly. We define a zero's order as its cone angle divided by 2π minus one.

For an original suspension endpoint cycle C and a band weight vector w, the peripheral coordinate is the sum over runs i of w_i times (1_C(i) − 1_C(i−1)). Refining both copies of a band at an internal row adds one regular marked point. Its new coordinate is the jump w_left − w_right. For the measured corpus all the jumps inside original runs vanish. The original endpoint cycles can still have nonzero boundary coordinates.

The most direct RLE1 acquisition works in the physically anchored encoded text. A byte can be a count only if the previous four input bytes are identical. It is a count exactly when those four bytes were all literals. Enumerating possible counts by backward search and resolving only neighbours within four positions recovers the full count support. On this corpus every possible count was isolated. This fact was detected from the run records and independently checked by a direct walk. The scalar fast path requires a certified constant run label. The richer transducer-grammar reference in the grammar directory can handle varying labels.

Every timing is a single-threaded development-host reference for acquiring the cuts. Output emission, the shipped residual-walk comparison and a ten-worker production decode are separate experiments.
