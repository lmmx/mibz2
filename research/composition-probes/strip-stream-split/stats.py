"""Phase diagnostic: front, first, and combined milliseconds."""
import sys, statistics as st
for f in sys.argv[1:]:
    pairs = {}
    for row in open(f):
        j,m,*v=map(int,row.split())
        assert m not in pairs.setdefault(j,{})
        pairs[j][m]=[x/1e6 for x in v]
    assert pairs
    print(f,len(pairs))
    for i in range(3):
        print(*(round(st.median(r[m][i] for r in pairs.values()),3) for m in (0,1)),
              round(st.median(r[1][i]/r[0][i] for r in pairs.values()),4))
