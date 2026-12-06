# Ordering fragments by their text

6 December 2026, 21:37. The owner asked Dot directly for ideas. Dot's reply, as the owner relayed it, and Claude's response are preserved verbatim.

## Owner prompt (21:37)

i asked dot directly if it had any ideas for this…

I don’t have a breakthrough in hand. I do have one concrete idea I’d test, and it’s different from making first return cheaper: **try to order fragments by matching their text, not their BWT row addresses.**

Suppose two fragments overlap on a string that occurs exactly once in the cyclic block. Then they’ve found their join: you don’t need to know either fragment’s row address to line them up. You can certify that uniqueness by counting the overlap’s BWT interval, without walking to locate it. The idea is to obtain a batch of overlapping fragments cheaply, join the certified ones by their text, and leave ambiguous joins to Open. The assembly rule is classical. The bet is that the decoder can get enough useful fragments without first following the very edges it’s trying to replace.

I’d try to kill it cheaply: **give it the fragments for free** on a held-out block and see whether unique-overlap joins actually cover substantial once-used Open work, including the identifier regions. If they don’t, drop it. If they do, the hard question is specific: where can we get those fragments from the input for less than the walk? I don’t have that construction yet, and without it this is an idea, not a decoder.

## Claude response

Dot's idea is the right kind of idea. It changes the coordinate from row addresses to text, which is exactly the move we said the residual needs. Its kill test is also the right first step. Three things sharpen it.

**1. Joining pieces is already free; the cost is in getting the pieces.** Open's four lanes already cut the cycle at sixteen marked rows and join the pieces at those rows, at no cost. So text-matched joins would only pay if the fragments themselves came from somewhere cheaper than walking. That is Dot's own "hard question", and it carries the whole idea.

**2. The price of fragments from the input has partly been measured already.** Pulling text out of the BWT without walking means enumerating contexts through the interval tree. That is the de Bruijn-graph view, which is BEST again: for unique k-mers the graph is just a path. assembly.md's §4 table counts the cumulative run/interval intersections needed to reach order k+1 on the held-out blocks:

| Order k | Intersections |
|---:|---:|
| 3 | 30.3M |
| 4 | 38.6M |
| 8 | 77.2M |

Open's whole decode takes 13.53M edges. Those intersections are sequential sweeps, not dependent loads, so the ratio isn't wall time. But it puts the burden on the idea from the start: the fragments must cost far less than enumerating contexts.

**3. GUIDs work against it twice.** A GUID's unique overlap is the GUID itself. For two fragments to share it, part of the random hex has to be produced twice. Running the "fragments for free" oracle on the identifier regions specifically, as Dot says, is exactly the test that matters.

So I'd run it as Dot proposes, with one addition: **report coverage separately for the GUID bytes.** If unique-overlap joins can't cover the random hex even when the fragments are free, the idea is dead where most of the residual lives, whatever it does elsewhere. I've added it as a lead in the synthesis programme, with the kill test first and the context-enumeration counts attached, so a peer can take it from there.

I've committed this response and Dot's message to the journal as `ordering-fragments-by-text.md`.
