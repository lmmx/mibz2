"""Reconcile the Rust observations with the independently replayed 233-block trace."""

from pathlib import Path
import csv, sys
from hashlib import sha256

assert __debug__
here = Path(__file__).resolve().parent


def read(p):
    with p.open() as f:
        return list(csv.DictReader(f))


data = read(Path(sys.argv[1]))
if len(sys.argv) > 2:
    assert (
        sha256(Path(sys.argv[2]).read_bytes()).hexdigest()
        == "d7e690cafe0c994cbe8976a5a63971de2dfe6881bed6107b4c3f08ba9665a6cb"
    )
reference = read(here.parent / "streaks/streak.csv")
assert len(data) == len(reference) == 233
for i, (obs, ref) in enumerate(zip(data, reference)):
    v = {k: int(x) for k, x in obs.items()}
    assert v["block"] == i == int(ref["block"]) - 1
    assert all(obs[f] == ref[f] for f in "m steps ties rules short_rules bands".split())
    assert v["short_parent"] <= v["gone_by_bands"] <= v["no_band"] <= v["rules"]
    assert v["short_parent"] <= v["short_child"] <= v["only_parent"] <= v["one_operand"]
    assert v["two"] + v["three"] - v["two_to_three"] == v["token_omitted"]
    assert v["step_omitted"] <= v["adjacent"] <= v["next_birth"]
    assert v["join_omitted"] <= min(v["next_birth"], v["one_slot_oracle"])
    for case in ("step", "join", "forward", "pair", "token"):
        assert v[case + "_written_parents"] <= v[case + "_omitted"] <= v[case + "_tries"]
six = [int(x["block"]) for x in read(here.parents[1] / "input.csv")]
assert six == [0, 2, 85, 143, 207, 210]
writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow(["field", "all", "six", "blocks_nonzero"])
for key in data[0]:
    if key == "block":
        continue
    values = [int(v[key]) for v in data]
    reduce = max if "peak" in key else sum
    writer.writerow(
        [key, reduce(values), reduce(values[j] for j in six), sum(x > 0 for x in values)]
    )
