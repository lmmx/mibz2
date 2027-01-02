import re,sys
n=None
for l in open(sys.argv[1]):
    if l.startswith('## '): n=l[3:].strip()
    m=re.search(r'of which absent (\d+)',l)
    if m: ab=int(m[1])
    m=re.search(r'scratch: DRAM (\d+) L3 (\d+)',l)
    if m: print(n,int(m[1])-ab)
    m=re.search(r'pages from start (\d+)',l)
    if m: print('   pages',m[1])
    if 'ALLDONE' in l: print(l)
