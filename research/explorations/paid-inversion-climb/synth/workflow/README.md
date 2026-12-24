# Workflow scripts (exact copies of what ran)

- `pic-synth-v1.js`: waves 1-3 as first launched (run wf_0d97152c-006), args `run1-args.json`.
- `pic-synth-v2.js`: the same loop plus the owner amendments of 2026-12-24 (contract rules 8-10): novelty
  field and recombination penalty, the state-bookkeeping rule from #4010's twin copies, Callgrind as a
  screening aid, witness and next action for each hypothesis with an immediate local commit by the worker
  and the checker (under `flock /home/user/scratch/pic/git.lock`), effort/cpu/wall kept apart in state, and
  finalists held while `args.calibrated` is false. Seed prompts are byte-identical to v1, so a v1 run can be
  resumed under v2 with its seed results cached.
- `pic-calib.js`: the blind calibration of the price screen on three controls (results in `../CAL/`).

Resume: `Workflow({scriptPath: <copy of pic-synth-v2.js>, args: {state: <../state.json>, wave_start: <next>,
waves: 3, slots: 16, max_nodes: 6, calibrated: <true only after CAL passes>}})`.
