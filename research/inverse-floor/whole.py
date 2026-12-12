import csv
rows=list(csv.DictReader(open("whole.tsv"),delimiter="\t"))
for h in (8,16):
    for eager in (0,1):
        pick=[x for x in rows if int(x["h"])==h and int(x["eager"])==eager]
        assert len(pick)==431
        r={k:(max if k in ('depth','peak','maxlen') else sum)(int(z[k]) for z in pick) for k in pick[0] if k not in ('block','h','eager')}
        print(h,eager,r)
        print("including all final probes",r["init"]+r["eval"],"before final gaps",r["init"]-r["finalgap"]+r["direct"])
