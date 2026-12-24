"""Independent exact group test, including successes not chosen by the DP."""
from itertools import product
from lift import lift,choose,runs


def main():
    count=smaller=0
    for q,limit in [(2,8),(3,5)]:
        for n in range(1,limit+1):
            partitions=sorted(range(1<<(n-1)),key=int.bit_count)
            for L in product(range(q),repeat=n):
                lf=[0]*n
                for i,j in enumerate(sorted(range(n),key=L.__getitem__)):lf[j]=i
                for selected in range(1,1<<n):
                    cores=[]
                    requests=[]
                    prev=None
                    for i,y in enumerate(lf):
                        if not selected>>i&1:continue
                        c=L[i]
                        fresh=prev is None or c!=L[prev] or y!=lf[prev]+1
                        if prev is not None:
                            # Cut somewhere between these successes or, if
                            # they share a core, keep their images unsplit.
                            source=(1<<i)-(1<<prev)
                            target=-1 if fresh else 1<<lf[prev]
                            requests.append((source,target))
                        if fresh:cores.append([])
                        cores[-1].append((y,y+1,i-y,c))
                        prev=i
                    def valid(z):
                        return all((z&s) or (t!=-1 and not(z&t)) for s,t in requests)
                    actual=lift(cores)
                    assert valid(sum(1<<(x-1) for x in actual))
                    for z in partitions:
                        if z.bit_count()>=len(actual):break
                        smaller+=1
                        assert not valid(z),(q,n,L,selected,actual,z)
                    count+=1
    print(count,'arbitrary sets of successes with fixed core identities')
    print(smaller,'strictly smaller partitions rejected')
    for n in (5,7,19,101,1001):
        g,v=choose(runs(b'bb'+b'a'*(n-2)),1)
        assert lift(g)==list(range(1,n))
        print('two runs, primitive rotation by two, n',n,'groups',n)


if __name__=='__main__':main()
