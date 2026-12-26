"""Compare the independent Rust census (indep/) with the W1 interval-maps outputs, block by block.
usage: python3 cmp_indep_w1.py INDEP.jsonl IVM.jsonl SPI_PREFIX FWD_PREFIX
  SPI_PREFIX/FWD_PREFIX: path prefixes; files are PREFIX-<tag>.jsonl (tags comma colon commacolon quote punct)
Prints per-field mismatch counts (0 means the independent implementation reproduces the inventor's count)."""
import json
import sys

ind = {d["id"]: d for d in map(json.loads, open(sys.argv[1]))}
ivm = {d["id"]: d for d in map(json.loads, open(sys.argv[2]))}
TAGS = [("comma", ","), ("colon", ":"), ("commacolon", ",:"), ("quote", '"'), ("punct", ",:{}[]")]
ids = sorted(set(ind) & set(ivm))
print(f"blocks compared: {len(ids)}")
mm = {}
def chk(k, a, b):
    mm.setdefault(k, [0, 0]); mm[k][1] += 1
    if a != b: mm[k][0] += 1
for i in ids:
    d, o = ind[i], ivm[i]
    chk("anat.r", d["r"], o["anat"]["r"]); chk("anat.lit_law", d["lit_law"], o["anat"]["lit_law"])
    chk("anat.lit_bands", d["lit_bands"], o["anat"]["lit_bands"]); chk("T_equal", d["T_equal"], True)
    for k in ("V", "p_self", "D", "Lam", "long", "lit", "max_word"):
        chk(f"open.{k}", d["open"][k], o["open"][k])
    for tag, sep in TAGS:
        for k in ("V", "p_self", "D", "Lam", "long", "lit", "max_word"):
            chk(f"ivm.{tag}.{k}", d[tag][k], o[f"sep:{sep}"][k])
        chk(f"ivm.{tag}.N_frag(oracle, p ignored) vs frag_intervals", d[tag]["frag_intervals"], o[f"sep:{sep}"]["N_frag"])
for tag, sep in TAGS:
    try:
        S = {d["id"]: d for d in map(json.loads, open(f"{sys.argv[3]}-{tag}.jsonl"))}
    except FileNotFoundError:
        continue
    for i in ids:
        if i not in S: continue
        d, s = ind[i][tag], S[i]
        chk(f"spi.{tag}.V", d["V"], s["V"]); chk(f"spi.{tag}.max_pieces", d["p_self"], s["max_pieces"])
        chk(f"spi.{tag}.words", d["D"], s["words"]); chk(f"spi.{tag}.Lam", d["Lam"], s["Lam_trie"])
        chk(f"spi.{tag}.cells", d["cells"], s["cells"]); chk(f"spi.{tag}.nfrag", d["frag_distinct"], s["nfrag"])
        chk(f"spi.{tag}.runs_single", d["runs_single_spi"], s["runs_single"]); chk(f"spi.{tag}.exact", s["exact"], True)
for tag, sep in TAGS[:3]:
    try:
        Fw = {d["id"]: d for d in map(json.loads, open(f"{sys.argv[4]}-{tag}.jsonl"))}
    except FileNotFoundError:
        continue
    for i in ids:
        if i not in Fw: continue
        d, f = ind[i][tag], Fw[i]
        chk(f"fwd.{tag}.fwd_events", d["fwd_events"], f["fwd_events"]); chk(f"fwd.{tag}.trie_nodes", d["trie_nodes"], f["trie_nodes"])
        chk(f"fwd.{tag}.psi_pieces_single", d["psi_single_fwd"], f["psi_pieces_single"]); chk(f"fwd.{tag}.exact", f["exact"], True)
        chk(f"fwd.{tag}.max_pieces", d["p_self"], f["max_pieces"])
bad = 0
for k, (a, t) in mm.items():
    flag = "" if a == 0 else "   <-- MISMATCH"
    if a and "oracle" not in k: bad += 1
    print(f"  {k:60s} mismatches {a:4d} / {t}{flag}")
print("RESULT:", "all non-oracle fields equal" if bad == 0 else f"{bad} fields with mismatches")
