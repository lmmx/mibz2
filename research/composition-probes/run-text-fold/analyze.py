from collections import Counter,defaultdict
from statistics import median
import csv
import sys
from pathlib import Path

def totals(folder,groups):
    d=defaultdict(Counter)
    for group in groups:
        for a in csv.DictReader(open(folder/(group+'.csv'))):
            d[a['arm']][int(a['rep'])]+=int(a['ns'])
    for arm,rounds in d.items():
        assert len(rounds)==5
        x=median(rounds.values())/1e6
        print(f'{arm:14s} median {x:8.2f} ms (freq {x*2.30/4.881:7.2f} quarter {x/4:7.2f})',*[round(u/1e6,2) for _,u in sorted(rounds.items())])

for folder in map(Path,sys.argv[1:]):
    groups=['train','test','c00','c07']
    for g in groups:
        if (folder/(g+'.csv')).exists() and (folder/(g+'.csv')).stat().st_size>100:
            print(folder,g)
            totals(folder,[g])
    if (folder/'test.csv').exists() and (folder/'test.csv').stat().st_size>100:
        print(folder,'primary')
        totals(folder,['train','test'])
