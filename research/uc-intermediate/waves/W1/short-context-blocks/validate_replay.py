"""Check the L16 replay against research/cost-map/results/block-costs.tsv (the ord-th Open block)."""
import csv, json
cm = [r for r in csv.DictReader(open("/home/user/mibz2/research/cost-map/results/block-costs.tsv"), delimiter="\t") if r["is_open"] == "1"]
pairs = [("m", "m"), ("ns", "strips"), ("N0", "init_nodes"), ("Nf", "final_nodes"), ("steps", "steps"), ("bot", "bot_wins"),
         ("top", "top_wins"), ("eq", "equal"), ("joins", "puts"), ("tape", "put_bytes"), ("bands", "bands"),
         ("short_bands", "bands_short"), ("long_bands", "bands_long"), ("long_visits", "long_spells")]
bad = {k: 0 for k, _ in pairs}; nb = 0
for line in open("out/replay-x1-train.jsonl"):
    r = json.loads(line); x = r["L16"]; c = cm[r["id"]]
    assert int(c["n"]) == r["n"]
    nb += 1
    for k, ck in pairs:
        if x[k] != int(c[ck]):
            bad[k] += 1
print("blocks", nb, "mismatches per field:", bad)
