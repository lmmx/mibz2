# The vector code is on the wrong path

**STOP at the machine-code gate.** Forecast e99acbb2d. The less
frequent partial flush has two packed right shifts and one packed
narrowing in a loop. In **every** D/J, 17/18-bit function the ordinary
32-code write still has 32 separate scalar shifts and halfword stores.
See [four disassemblies](evidence/E4-flush.txt), including the branch
at D17 0x15e5f on equality to 32, and [loop counts](evidence/E4-hot.txt).
The 12-lane part alone met its instruction budget. That was insufficient.

The original automated check in lanes.py detected the instructions
anywhere in the function, let the wiki cells start and missed this
failure. During manual verification I stopped the script before h06.
Both wiki subprocesses completed their output, page and CRC assertions.
The two raw files remain for audit, with no performance score. The
reproduction now stops on the added full-flush check. This is an
experiment design failure and a negative code-generation result. No
fresh public timing or malformed-input claim. No further traversal
unroll, alignment or compiler-parameter search. 0.5.42 still leads.

A separate successor would have to remove label formation or use a
source-side property without paying a visit pass. The new measurements
show why scalarizing into a second pass is insufficient.
