"""Replay frozen hybrid paths and seek certificates of a phase-role bottleneck."""

import csv
import json
from pathlib import Path
import random
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check as tier


def main():
    diagnostics = []
    witnesses = []
    for k in (48, 64):
        perm, original_labels = tier.oc.tier_double(k)
        for seed in tier.SEEDS:
            rows, successors, obs = tier.oc.init(perm, original_labels, "itin")
            rng = random.Random(seed)
            round_number = 0
            while len(rows) > 1:
                labels, d = tier.oc.bands(rows, successors, obs)
                inverse = {y: x for x, y in successors.items()}
                block = {y for y in rows if labels[inverse[y]] == labels[y]}
                if block:
                    removed = block
                else:
                    atoms, corners, _, _ = tier.oc.structure(rows, successors, labels)
                    selected, fixed = tier.hybrid(rows, successors, labels, d, atoms, corners, rng)
                    fixed_p = {a for a, _ in fixed}
                    fixed_q = {b for _, b in fixed}
                    mass = lambda keys: sum(atoms[key][1] - atoms[key][0] for key in keys)
                    compatible = [key for key in atoms if key[0] != key[1]
                                  and key[0] not in fixed_q and key[1] not in fixed_p]
                    unrestricted, fallback = tier.stretch(rows, successors, labels, d, atoms, corners, random.Random(9))
                    assert not fallback
                    record = dict(k=k, seed=seed, round=round_number, rows=len(rows), bands=d,
                                  phase_mass=mass(fixed), hybrid_mass=mass(selected),
                                  compatible_upper_bound=mass(compatible),
                                  unrestricted_stretch_mass=mass(unrestricted),
                                  fixed_roles=len(fixed_p | fixed_q))
                    diagnostics.append(record)
                    if mass(unrestricted) > mass(compatible):
                        witness_removed = {rows[i] for key in unrestricted
                                           for i in range(atoms[key][0], atoms[key][1])}
                        r2, f2, o2 = tier.oc.induce(rows, successors, obs, witness_removed)
                        tier.check_state(perm, original_labels, r2, f2, o2)
                        assert tier.oc.bands(r2, f2, o2)[1] <= d
                        witnesses.append(dict(**record, fixed_p=sorted(fixed_p), fixed_q=sorted(fixed_q),
                                              phase_atoms=sorted(fixed), unrestricted_atoms=sorted(unrestricted),
                                              atoms=[dict(source=a, target=b, lo=v[0], hi=v[1])
                                                     for (a, b), v in sorted(atoms.items())],
                                              corners=sorted(corners), kept_rows=rows))
                    removed = {rows[i] for key in selected for i in range(atoms[key][0], atoms[key][1])}
                rows, successors, obs = tier.oc.induce(rows, successors, obs, removed)
                round_number += 1
    with (tier.OUT / "role_lock.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=list(diagnostics[0]))
        writer.writeheader()
        writer.writerows(diagnostics)
    # One smallest certified state suffices; retain the complete count separately.
    witnesses.sort(key=lambda x: (x["rows"], x["k"], x["seed"], x["round"]))
    report = dict(pair_states=len(diagnostics), certificate_count=len(witnesses),
                  smallest_witness=witnesses[0] if witnesses else None)
    (tier.OUT / "role_lock.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({"pair_states": len(diagnostics), "certificate_count": len(witnesses),
                      "smallest": {key: witnesses[0][key] for key in diagnostics[0]} if witnesses else None}))


if __name__ == "__main__":
    main()
