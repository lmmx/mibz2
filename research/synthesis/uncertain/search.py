"""Sliding positive difference for a real follower interval."""
import itertools
for unknown in sorted(set(itertools.permutations('001'))):
    word='100'+''.join(unknown)+'0'
    G=list(itertools.accumulate((int(x=='0') for x in word),initial=0))
    pair=[(5,7)]
    for i in range(4):pair.append(tuple(G[j] for j in pair[-1]))
    print(word,*pair)
    assert pair[-1][1]-pair[-1][0]==1
