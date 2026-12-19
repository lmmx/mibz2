# Out-of-sample freeze (core projector, hot-loop sweep)

Frozen before reading any timing of the sweep. Only the variant commits and the
frozen plans were read; no result, summary or timing file.

| kernel | variant commit (origin) | harness binary | profile input | input SHA-256 |
|---|---|---|---|---|
| MTF front | b5cd3c6405 | `front-screen` (release) | `mtf.dump` (plan's input) | 4eda6014509152ab2c8d6fbf089f26fd68e78d0a7a0deb4f5a6d20af26392795 |
| Huffman | 16b13edcbb | `hlc-huff-screen` (release) | `huff.dump` (from the branch's capture.patch) | 1cf593e6f806c7b238c9ab2bbfd527973581054f3c457b1eb8a772d221874679 |

Branch profiles (`profiles/`) come from Callgrind on this VM, with the harness
output discarded or in check mode (`tools/branch_profile.py`).

The scored prediction is `PREDICTIONS.txt` (from `rank.py` over the TSVs written
by `predict.sh`): each arm's predicted cycles a call in its hot loops, its ratio to
A and its tie class at the projectors' 8.5% resolution. Two CPU models are
frozen: `skylake` (dispatch 4) and `emeraldrapids` (dispatch 6, Golden
Cove-class; the MTF plan names an Emerald Rapids host). The model used for each
score is the one matching the host that measured it; if the host is unknown,
both are scored and neither is preferred after the fact.

Compiler-merged arms (identical machine code, so the model cannot separate
them): A2≡A, V2≡V0, V12≡V1, V123≡V13 in MTF.

Pass rule, stated before reading: the prediction succeeds for a kernel if the
measured best arm is in the predicted class 1 and no pair the model separates by
a class is measured in the opposite order by more than the measurement's own
resolution. Anything else is a miss, and no revision after the miss counts as a
prediction.
