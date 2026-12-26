# Counterexample columns (inputs for the SPI-CLOSURE s4 / s6 check list)

`counterexample-columns.tar.xz` preserves the admissible-size adversarial columns used by the reconciliation and its
check, so they do not live only in the session scratchpad:

- `rec/synth/bNNNN.{L,T}` + manifest: columns 141, 144, 145, 240, 241, 256, 303, 304, 305, 401, 402, gathered from the
  six readers' generators by `../reconcile/cmd/gather_witnesses.py` (new ids 141-402; RECONCILE s2 maps each to its
  phenomenon X1-X14);
- `rcheck/data/synth/` (901-903, the checker's own omega-order eBWT columns from `../check/cmd/witness.py`) and
  `rcheck/rdata/synth/` (reader witnesses 44, 45, 105 copied fresh).

Use: extract into a scratch dir and point the W2 malformed driver at it, e.g.
`tar -xJf counterexample-columns.tar.xz -C $SCRATCH && FK=fk2 python3 -I ../../spi--check/tools/malformed_run.py $SCRATCH/rec/synth 141 144 145 ...`
(see `../reconcile/cmd/COMMANDS.sh`, `../check/cmd/COMMANDS.sh`). Constructor outputs (`synth-xp-*`) are regenerable
from these inputs and are not stored.
