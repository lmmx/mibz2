"""Check the pre-existing earned census before building a new consumer."""
from pathlib import Path
import re

P = Path(__file__).resolve().parents[1]
source = (P / "results/census_ew_x1.txt").read_text()
v = {k: int(n) for k, n in re.findall(r"\b(\w+): (\d+),", source)}
n = 209_700_196
assert v["blocks_attempted"] == v["blocks_ok"] == 233
assert sum(v["hits_" + k] for k in ["j1", "j2", "j3", "j4", "interior"]) == 12026
print("Existing accepted Open jobs", v["blocks_ok"])
print("x4 logical pre-output bytes", 4 * v["raw_bytes_in"])
print("x4 eligible final output bytes", 4 * v["final_bytes_out"])
print("Share of the entire output", v["final_bytes_out"] / n)
assert v["raw_bytes_in"] >= 0.95 * n and v["final_bytes_out"] >= 0.95 * n
trials = sum(len(p.read_text().splitlines()) - 1 for p in (P / "results").glob("*.tsv") if p.stem != "verify")
assert trials == 194
print("Recorded timing rows", trials, "remaining", 250 - trials)
