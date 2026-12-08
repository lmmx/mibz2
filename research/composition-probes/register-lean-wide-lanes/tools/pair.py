import sys, math, collections
# usage: pair.py FILE NUM_ARM DEN_ARM
f, a, b = sys.argv[1:4]
T={1:12.706,2:4.303,3:3.182,4:2.776,5:2.571,6:2.447,7:2.365,8:2.306,9:2.262,10:2.228,11:2.201,12:2.179,13:2.160,14:2.145,15:2.131,16:2.120,17:2.110,18:2.101,19:2.093,20:2.086}
d=collections.defaultdict(dict)
for line in open(f):
    p=line.rstrip('\n').split('\t')
    if p[0]!='ROW': continue
    d[p[4]][(p[3],p[5])]=float(p[6])
lr=[math.log(d[a][k]/d[b][k]) for k in d[a]]
n=len(lr); m=sum(lr)/n; sd=math.sqrt(sum((x-m)**2 for x in lr)/(n-1)); t=T.get(n-1,1.96)*sd/math.sqrt(n)
print(f"{f.split('/')[-1]}\t{a}/{b}\tn={n}\tgeomean={math.exp(m):.4f}\tci95=[{math.exp(m-t):.4f},{math.exp(m+t):.4f}]")
