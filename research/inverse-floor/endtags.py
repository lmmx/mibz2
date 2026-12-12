import csv
rows = [{k: int(v) for k,v in x.items()} for x in csv.DictReader(open("endtags.tsv"),delimiter="\t")]
assert len(rows)==431
print("measure total max")
for k in tuple(rows[0])[1:]:
    print(k,sum(r[k] for r in rows),max(r[k] for r in rows))
