"""Compare the balanced memo oracle with the arbitrary binary parse bound."""
import sys
from price import read
import csv
from collections import Counter

for split in sys.argv[1:]:
    b=read("b-"+split)
    a=Counter()
    with open("data/c-"+split+".tsv") as f:
        for row in csv.DictReader(f,delimiter="\t"):
            a.update({k:int(v) for k,v in row.items()})
    assert a["n"]==b[32]["n"]
    for t in (4,8,16,32):
        # Binary eager evaluation includes the padded last token's children.
        assert 0<=a["u"+str(t)]-b[t]["used"]<=((32//t)-1)*{"train":117,"held":116,"distinct":256}[split]
    print(split,"primitive?",a["period"]==a["n"],"n",a["n"])
    for key in ("u1","u2","u4","u8","u16","u32","probes","variable_lb"):
        f=a[key]/a["n"]
        print(key,a[key],round(f,6),round(f*4.45,5),round(f*1.33,5))
