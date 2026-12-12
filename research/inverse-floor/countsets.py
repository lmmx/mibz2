from tolls import read
s=read("countsets")
assert len(s)==431
print("field sum max nonzero_blocks")
for k in s[0]:
    print(k,sum(x[k] for x in s),max(x[k] for x in s),sum(x[k]>0 for x in s))
print("cyclic prefix blocks",sum(x["cyc"]==x["start"] for x in s))
print("clean prefix blocks",sum(x["events"]==x["prefix"] for x in s))
