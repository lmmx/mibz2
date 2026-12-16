# Remove two bounds checks and intermediate spills

The [prepared comparison](data/packed.txt) missed on all three
files. GNU objdump of the packed probe, from the first to the
backwards jump of its complete 32-lane inner loop on this host.

| Walk | Addresses inclusive | Instructions | Branches | Stack references |
|---|---|---:|---:|---:|
| #3509 | 2c0c0–2c798 | 310 | 33 | 90 |
| packed | 2e4c0–2f260 | 783 | 65 | 157 |

These are static counts with one line per instruction, no raw bytes.
The 8-way bank spills code words before it can combine them with
directory loads. Both arrays carry runtime length checks per lane.

Use the single rescue allowed by PROTOCOL.md. Preallocate two full
power-of-two address spaces, 2 MiB of entries plus 64 KiB directory
including the stopping area. Narrow the two addresses into their
domains with masks. Flip the directory rotation so adding the raw
code gives the successor in low bits. Keep the output byte in the
high eight. Form four lanes at once to keep the codes in registers.
Keep safe indexing, the same controls, inputs, protocol and decision.
Charge filling and resetting the artificial regions on every call.
A failure closes this representation.
