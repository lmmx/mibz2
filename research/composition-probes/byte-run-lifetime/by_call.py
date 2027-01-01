"""Per call index distribution from the same i9 bundle as account.py."""
import sys, statistics, collections
sys.dont_write_bytecode=True
from account import rows,duration,wall
sets=collections.defaultdict(list)
for row in rows:
    c=collections.Counter()
    for _,i,_,stage,kernel,period in row['cells']:
        c[i,stage,kernel]+=period/1e6
    for i,m in enumerate(row['ms']):
        sets[i].append((row['round'],m,c[i,'rle1',False],c[i,'rle1',True],c[i,'crc',False],
                        sum(v for (j,s,k),v in c.items() if j==i and s!='rle1' and k)))
print('Raw sampled ms without wall renormalisation')
print('call round wall user_RLE kernel_RLE user_CRC other_kernel')
for i,vals in sets.items():
    for row in vals:print(i,*row)
    print(i,'mean',*[round(statistics.mean(col),3) for col in list(zip(*vals))[1:]])
