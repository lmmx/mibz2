import csv
from collections import Counter
def run():
    a=[{k:float(v) if k in ["exact","cover","simple"] else int(v) for k,v in r.items()} for r in csv.DictReader(open("front.tsv"),delimiter="\t")]
    assert len(a)==431*14
    print("mode startup need fail sum_steps pct_steps sum_lines pct_lines groups max_groups bits lowerMB coverMB simpleMB unfixed_pct")
    for mode in (0,1):
        for s in [2,4,8,16,32,64,128]:
            z=[x for x in a if (x["mode"],x["startup"])==(mode,s)]
            assert len(z)==431
            t=Counter()
            for x in z:
                assert x['exact']-1e-4<=x['simple']
                t.update(x)
            print(mode,s,max(x['need'] for x in z),t['fail'],t['depth'],round(t['depth']*100/t['m'],3),t['lines'],
                  round(t['lines']*100/t['f'],3),t['groups'],max(x['groups'] for x in z),round(t['exact']),
                  *[round(t[k]/8e6,6) for k in ["exact","cover","simple"]],round(t['last']*100/t['f'],3))
if __name__=="__main__":run()
