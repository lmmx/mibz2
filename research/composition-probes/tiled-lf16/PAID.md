# Pay for the LF table

The bounded oracle on four full tables qualifies by geometric
means. Relative to #3509 its paired CPU ratios were 0.832
[0.637,1.085] on text, 0.849 [0.758,0.952] on random and 0.916
[0.811,1.034] on records. The uncertainty warrants a separate
paid screen. The fixed lookup addresses removed both per-lane
branches. The new full loop at 2e6a0–2f035 has 524 instructions,
66 stack references and one branch, measured as in BOUNDED.md.
Each retained table now occupies 2,162,688 bytes including ramps.
The measurements so far do not pay for its construction.

## Frozen comparison

Consume exactly the products of the default compact scanner and
front end, Runs on the runs route and the expanded last column
otherwise. Construct links, walk and assemble into reusable output.
Use the stock builder and walk, the same builder with the checked
distance walk, and direct construction into the bounded 16-bit
representation. Use identical inputs with no untimed copies between
blocks. Include all initial allocations, initialisation, scratch
management and output. Start each arm from empty on each pass.
Measure total wall and thread CPU. Also retain a separate build-only
series with all output demanded to account for excess setup cost.
Upstream decoding, RLE1 and CRC are outside this stage.

Use PROTOCOL.md's pins, compiler, affinity and parity requirements.
All fields of every entry, the block length, inverse output and
restored table must match on every tested block. The small route
remains unchanged below 131,072. Check boundary records and alphabets.
Refuse invalid sizes, record tilings and inconsistent counts before
the walk. Rejected inputs cannot feed partial tables to the walker.

Screen the same four blocks per input for one warm and 12 balanced
measured rotations over six orders, three repeats per pass. One
further construction is allowed only to attack a measured bottleneck
on these training blocks. A version earns confirmation if CPU is
below both controls on text or both dense inputs and within 1.05
of both on all three. Stop the timed series otherwise. Freeze code
before any remaining block is timed. Use 18 rotations, one pass
per arm on all remaining large blocks. Require a paired 95% log-t
CPU interval below one versus both controls on text or on both
dense inputs, and no clear loss against either on the other inputs,
before complete reader tests. No outlier removal or timing retries.
The local experiments grant no adoption or workstation authority.
