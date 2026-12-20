"""Reprice the bounded model. Counts first, tariffs in active CPU ms last."""
import csv
import json
from pathlib import Path

here = Path(__file__).resolve().parent
research = here.parents[1]
prices = research / "cost-map/results"
p = json.loads((prices / "i9-prices.json").read_text())
cost = p["atlas_primitives"]
ghz = json.loads((prices / "i9-floors.json").read_text())["machine"]["ghz_10t"]
op = 1 / (4 * ghz)  # explicit optimistic 4 scalar operations/cycle scenario
read = cost["seq_read_l1l2_byte"]["ns_10t"]
write = cost["word_copy_chunk32_byte"]["ns_10t"]


def table(path):
    with path.open() as f:
        return [{k: int(v) for k, v in row.items()} for row in csv.DictReader(f, delimiter="\t")]


def ceil(n, d):
    return (n + d - 1) // d


rows = table(here / "blocks.tsv")
runs = table(research / "whole-span/results/runs-and-psi-k-233.tsv")
assert len(rows) == len(runs) == 233
for a, b in zip(rows, runs, strict=True):
    assert (a["block"], a["n"], a["r"]) == (b["block"], b["n"], b["r"])
    assert a["orbit"] == a["n"]
    a["records"] = b["records"]
    a["period"] = a["n"] - a["border"]
    a["actions"] = a["copies"] + a["literals"]


def total(f):
    return sum(f(x) for x in rows)


def col(k):
    return total(lambda x: x[k])


assert col("n") == p["counts_x1"]["n"]
assert col("records") == p["counts_x1"]["mtf_runs"]
assert col("actions") == 15040731 + 5488957
for k in rows[0]:
    xs = sorted(r[k] for r in rows)
    print(k, sum(xs), xs[0], xs[116], xs[-1])
print("unbordered", total(lambda x: x["border"] == 0))
for k in ("r", "actions"):
    ratios = sorted(x[k]/x["n"] for x in rows)
    print(k, "fraction", ratios[0], ratios[116], ratios[-1])
print("W5 coverage", 1 - col("literals")/col("n"))
hops = total(lambda x: ceil(x["n"], x["maxW"]))
assert hops == 322071
print("W6 min dispatch", hops, "at L1", 4e-6 * hops * cost["rand_hop_mlp_open_l1"]["ns_10t"])


def units(k, b):
    return total(lambda x: ceil(x[k], b))


def price(label, ns):
    print(f"{label:28s} {4e-6 * ns:.6f} ms")


inputs = units("period", 64)
outputs = units("n", 64)
loads = units("period", 8)
stores = units("n", 8)
print("raw line reads/writes, word loads/stores", inputs, outputs, loads, stores)
price("raw line reads", inputs * 64 * read)
price("output lines", outputs * 64 * write)
io = (inputs * read + outputs * write) * 64
price("raw I/O", io)
price("scalar work only", op * (loads + stores + col("reg16")))
price("raw + distinct", io + col("fresh") * op)
price("raw + reg16", io + col("reg16") * op)
price("F0 unrounded bytes", col("n") * write + 2 * col("records") * read)
for k in ["r", "records"]:
    per = 8 if k == "r" else 2
    minimum = total(lambda x: ceil(x[k] - x["border"], 64 // per))
    print(k, "mandatory lines", minimum, "of", units(k, 64 // per))
    price(k + " + delivery", 64 * (minimum * read + outputs * write))
print("full input word scan vs minimum", stores - loads)
print("full table cold lines", units("n", 16))
for m, k in [(32768, "miss32K"), (262144, "miss256K"), (2097152, "miss2M")]:
    print(m, "blocks fitting, T / 8r / 4r / 4r + alphabet start+count",
          *(total(lambda x: f(x) <= m) for f in
            [lambda x: 4*x["n"], lambda x: 8*x["r"], lambda x: 4*x["r"],
             lambda x: 4*x["r"] + 8*x["sigma"]]))
    price(k + " read traffic only", col(k)*64*read)
    # One conventional external merge sort of 8-byte records, not a lower bound.
    # Initial runs use half M. Conservative fan-in leaves room for buffers and heap.
    def passes(n):
        count, depth = ceil(8*n, m//2), 1
        while count > 1:
            count = ceil(count, m//512)
            depth += 1
        return depth
    print(m, "merge passes including formation", sorted({passes(x["n"]) for x in rows}))
    price("one record sort, I/O", total(lambda x: passes(x["n"])*ceil(x["n"], 8))*64*(read+write))

l1, l2, l3 = [cost["rand_hop_mlp_open_"+k]["ns_10t"] for k in ("l1", "l2", "l3")]
price("direct chase, tier tariffs", col("n")*l1 + col("miss32K")*(l2-l1) + col("miss256K")*(l3-l2))
price("symbol reads if LUT scan", p["counts_x1"]["huff_syms"] * cost["huff_sym"]["ns_10t"])

price("RAM plus I/O, separate", io + op * (loads + stores + col("reg16")))
print("hard family below uses only the same lengths, NOT corpus evidence")
extra_words = total(lambda x: ceil(max(0, 7*(x["n"]-1) - 1280), 64))
print("extra worst-case word reads", extra_words)
price("hard family word issue", op * (2*stores + extra_words))
for m in (32768, 262144, 2097152):
    after = total(lambda x: ceil(max(0, 7*(x["n"]-1) - 1280 - 8*m), 512))
    print("M", m, "extra worst-case reads", after)
    price("hard family I/O", (outputs*(read+write) + after*read)*64)
    k = 56249
    stride_n = 16*k + 1
    stride_misses = max(0, stride_n - (stride_n-1)*(m//64)//k)
    print("stride misses for one n =", stride_n, stride_misses)
    print("stride read ns/block", stride_misses*64*read)
