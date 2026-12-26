"""Per-block join of the checkpoint's TRAIN117 census with W1's exact SPI(',') constructor counts."""
import json, sys
ck = json.load(open(sys.argv[1]))["records"]
w1 = {json.loads(l)["id"]: json.loads(l) for l in open(sys.argv[2])}
fw = {json.loads(l)["id"]: json.loads(l) for l in open(sys.argv[3])}
S = lambda f, rs: sum(f(x) for x in rs)
r = S(lambda x: x["r"], ck); n = S(lambda x: x["n"], ck)
rows = []
def cmp(name, a, b):
    rows.append((name, a, b, a - b)); print(f"{name:34s} ckpt {a:>12,} W1 {b:>12,} diff {a-b:+,}")
cmp("r", r, S(lambda x: x["r"], w1.values()))
cmp("V", S(lambda x: x["V"], ck), S(lambda x: x["V"], w1.values()))
cmp("D (words)", S(lambda x: x["D"], ck), S(lambda x: x["words"], w1.values()))
cmp("Lambda bytes", S(lambda x: x["lambda"], ck), S(lambda x: x["Lam"], w1.values()))
cmp("p_self vs W1 max_pieces", S(lambda x: x["p_self"], ck), S(lambda x: x["max_pieces"], w1.values()))
cmp("p_self vs W1 raw_pieces(bwd)", S(lambda x: x["p_self"], ck), S(lambda x: x["raw_pieces"], w1.values()))
cmp("n_trie vs W1 fwd trie_nodes", S(lambda x: x["n_trie"], ck), S(lambda x: x["trie_nodes"], fw.values()))
cmp("in1 vs W1 runs_single", S(lambda x: x["in1"], ck), S(lambda x: x["runs_single"], w1.values()))
cmp("out1 vs W1 fwd psi_pieces_single", S(lambda x: x["out1"], ck), S(lambda x: x["psi_pieces_single"], fw.values()))
mism = [o["ord"] for o in ck if o["p_self"] != w1[o["ord"]]["max_pieces"]]
print("blocks with p_self != W1 max_pieces:", len(mism), mism[:20])
mism = [o["ord"] for o in ck if o["D"] != w1[o["ord"]]["words"]]
print("blocks with D != W1 words:", len(mism), mism[:20])
print("fwd events/r (W1/W2 forward):", S(lambda x: x["fwd_events"], fw.values()) / r)
X = 26567581 / 13042101
print("x1 scale", X, "r x1", r * X / 1e6, "V x1", S(lambda x: x["V"], ck) * X / 1e6, "p_self x1", S(lambda x: x["p_self"], ck) * X / 1e6,
      "D x1", S(lambda x: x["D"], ck) * X / 1e6, "Lambda KiB/blk", S(lambda x: x["lambda"], ck) / 117 / 1024, "n", n)
print("n_ref x1 M", S(lambda x: x["n_ref"], ck) * X / 1e6, "both1_nonsep x1 M", S(lambda x: x["both1_nonsep"], ck) * X / 1e6,
      "core_nonsep x1 M", S(lambda x: x["core_nonsep"], ck) * X / 1e6, "r_c/blk", S(lambda x: x["r_c"], ck) / 117,
      "patricia/blk", S(lambda x: x["n_patricia"], ck) / 117, "Q' mean", S(lambda x: x["q_pieces"], ck) / 117)
