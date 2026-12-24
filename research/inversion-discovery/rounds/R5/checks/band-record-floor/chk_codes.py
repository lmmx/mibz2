"""Does dropping LONG dedup (BE / A-tape) push any Open block past the packed-link code limit?
Open packs links as code<<bits | rank, bits = ceil(log2 m), bit 31 clear (open-structure 1.6): fast path needs
codes < 2^(31-bits); codes = 256 literal + one per short band + one per LONG slot (Open: deduplicated).
Reads block-costs.tsv only (no captures)."""
import csv, math
rows = [r for r in csv.DictReader(open("/home/user/mibz2/research/cost-map/results/block-costs.tsv"), delimiter="\t") if r["is_open"] == "1"]
worst = []
over = 0
for r in rows:
    m = int(r["m"]); bits = max(1, math.ceil(math.log2(m)))
    lim = 1 << (31 - bits)
    codes_nodedup = 256 + int(r["bands_short"]) + int(r["bands_long"])
    worst.append((codes_nodedup / lim, int(r["block"]), m, bits, codes_nodedup, lim))
    over += codes_nodedup >= lim
worst.sort(reverse=True)
print("blocks", len(rows), "over limit without LONG dedup:", over)
for w in worst[:5]:
    print("  ratio %.3f block %d m %d bits %d codes(no dedup) %d limit %d" % w)
