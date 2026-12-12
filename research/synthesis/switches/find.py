from itertools import permutations,product
s=range(6)
def primitive(P,Q):
    S={0}
    for _ in range(50):
        S={p[a] for a in S for p in (P,Q)}
    return len(S)==6
for P in permutations(s):
    if P[3]!=0 or P[0]!=5: continue
    if not primitive(P,P[3:]+P[:3]): continue
    sets=[list(permutations([i for i in s if i not in (P[j],P[j+3])])) for j in range(3)]
    for M in product(*sets):
        Q=tuple(M[i%3][i//3] for i in s)
        R=tuple(M[i%3][2+i//3] for i in s)
        if len(set(Q))<6 or len(set(R))<6: continue
        if primitive(Q,R):
            print(P,Q,R)
            quit()
