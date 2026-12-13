"""T12 reference check: the Rust probe's round-synchronous closure (carry_depth.rs, --columns) against the journal's
Python checkers on every single-cycle column (binary <= 12, ternary <= 8, quaternary <= 7) and on the 18:01Z split
rotation family.

- free steps = closure_global (wake_rule_check.py), the collapsed normal forms are equal;
- rounds = free_rounds (rotation_family_check.py: a global scan a round, greedy disjoint in corner order), so the
  wake-rule queue never misses a free corner;
- the longest carry is at most the rounds, and for the split rotation family the rounds are k + 1.

Usage: python3 check_small.py PATH/TO/carry_depth_binary   (run from the repository root)"""
import json, os, subprocess, sys

J = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../docs/journal/2026-12-08-routing-and-spelling")
sys.path.insert(0, os.path.abspath(J))
from rauzy_lane_packet_check import geometry  # noqa: E402
from rauzy_pieces import single_cycle_columns  # noqa: E402
from wake_rule_check import closure_global, collapsed  # noqa: E402
from rotation_family_check import free_rounds, fam  # noqa: E402


def rust(exe, cols):
    inp = "\n".join(",".join(map(str, c)) for c in cols) + "\n"
    out = subprocess.run([exe, "--columns"], input=inp, capture_output=True, text=True, check=True).stdout
    return [json.loads(line) for line in out.splitlines()]


if __name__ == "__main__":
    exe = sys.argv[1]
    cols = [col for col, _ in single_cycle_columns(((2, 12), (3, 8), (4, 7)))]
    res = rust(exe, cols)
    agree = rounds_agree = carry_ok = 0
    hist = {}
    for col, o in zip(cols, res):
        g = dict(geometry(col)); n = closure_global(g)
        cg = [list(t) for t in collapsed(g)]
        agree += o["steps"] == n and o["collapsed"] == cg
        fr = free_rounds(dict(geometry(col)))
        rounds_agree += o["rounds"] == fr
        carry_ok += o["carry"] <= o["rounds"]
        hist[o["rounds"]] = hist.get(o["rounds"], 0) + 1
    print(f"{len(cols)} single-cycle columns: steps and normal form = global closure {agree}; "
          f"rounds = global-scan rounds {rounds_agree}; carry <= rounds {carry_ok}")
    print("rounds distribution:", dict(sorted(hist.items())))
    ks = (7, 9, 11, 15, 21, 31, 41, 61)
    fam_res = rust(exe, [fam(k, True) for k in ks])
    for k, o in zip(ks, fam_res):
        print(f"split rotation k={k}: steps {o['steps']} (2k = {2*k}), rounds {o['rounds']} (k+1 = {k+1}), carry {o['carry']}")
        assert o["steps"] == 2 * k and o["rounds"] == k + 1
    assert agree == rounds_agree == carry_ok == len(cols)
