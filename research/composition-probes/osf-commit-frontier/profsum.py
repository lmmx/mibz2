import statistics as st,sys
r=[list(map(int,l.split())) for l in open(sys.argv[1])]
assert all(len(x)==57 for x in r)
print("hits raw_bytes regions edits", len(r),*(sum(x[i] for x in r) for i in range(3)))
assert len(r)==233 and sum(x[2] for x in r)==12026
for i,name in enumerate(["paid","grant","fused" if "fused" in sys.argv[1] else "no-crc","grant-no-crc","precorrected+crc","whole"]):
    cols=[x[3+i::6] for x in r]
    print(name,"ms",round(sum(map(st.median,cols))/1e6,3),"ms by rep",*(round(sum(q)/1e6,2) for q in zip(*cols)))
