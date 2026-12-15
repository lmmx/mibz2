from collections import Counter
import csv, sys

rows = [{k: int(v) for k, v in r.items()} for r in csv.DictReader(open(sys.argv[1]))]
for i, name in enumerate(["ordinal", "add", "xor", "digit"]):
    for b in [7, 6]:
        r = [a for a in rows if a["mode"] == i and a["b"] == b]
        print(name, b)
        for k in ["n", "out", "in", "self", "nonzero", "first", "tail"]:
            mx = k + "_max"
            sm = k + "_sum"
            print(
                k,
                max(z[mx] for z in r),
                sum(z[sm] for z in r),
                sum(z["used"] for z in r if z[mx] <= 256),
                sum(z["used"] for z in r if z[mx] <= 128),
            )
