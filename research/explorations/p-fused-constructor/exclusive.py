"""Diagnostic attribution by exclusive Callgrind function, only in measured stage 3.

Rep iterations and, in this Valgrind, masked-store lanes may be separate
instructions here. The join model.tsv is the decision counter.
"""
from collections import Counter
import re
import sys

names={}
by_name=Counter()
live=keep=skip=False
for row in open(sys.argv[1],errors='replace'):
    m=re.match(r'(c?fn)=\((\d+)\)(.*)',row)
    if m:
        kind,key,name=m.groups()
        if name.strip():
            names[key]=name.strip()
        if kind=='fn':
            current=names[key]
    if row.startswith('desc: Trigger: '):
        s=row.strip().split()[-1]
        live = s=='begin' or (live and s!='end')
        keep=live and s=='constructor'
        skip=False
    if not keep:
        continue
    if row.startswith("calls="):
        skip=True
    elif re.match(r'^(?:[+-]?\d+|\*) \d+',row):
        if not skip:
            by_name[current]+=int(row.split()[1])
        skip=False
assert by_name
print('Ir\tfunction')
for f,n in by_name.most_common():
    print(n,f,sep='\t')
