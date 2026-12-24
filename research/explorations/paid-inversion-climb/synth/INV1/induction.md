# INV1 induction: inventor for the induction-compute cell (Strips->Induced 31.9, Arena->Induced 22.09)

Status: IN PROGRESS (skeleton). Build-free: Python 3 + numpy on the shared captures only; no compile.
Pin: decoder origin/master `10ffe9de12b6` (shipped source /home/user/scratch/pic/base/src); captures per
`../../captures/MANIFEST.json`.

## Cell and budgets

- Strips->Induced: arena 9.819 + eliminate 32.666 = 42.485 ms x1; budget after the 3% bar 31.9 (39.89 ns a strip).
- Arena->Induced: eliminate 32.666; budget 22.09 (28.21 ns a strip). A 10.58 ms saving is 32.4% of
  elimination, or 24.9% of arena + elimination.

## STOPs read for the cell (binding cost in brackets)

(to be filled)

## Simulation of the shipped kernel on the captures

(to be filled: scripts/elimsim.py)

## Candidates

(to be filled)

## Verdict

(pending)
