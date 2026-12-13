// Relabel only one half of a two-colouring. Even output slots keep their
// fixed source. Odd output slots hold a matched target, then any leftovers.
// The three rank partitions are independent of the text and the schedule.
struct Match {
    int m,kind,k;
    vector<int> target;
    Match(int n,int partition):m(n),kind(partition),k(n/2),target(k,-1){}
    int fixed(int i) const {
        if(kind==0)return 2*i;
        if(kind==1)return i;
        int j=(i/16)*32+i%16;
        return i>=k/16*16 ? 2*(k/16*16)+i%16:j;
    }
    int other(int i) const {
        if(kind==0)return 2*i+1;
        if(kind==1)return m-k+i;
        return fixed(i)+(i>=k/16*16 ? m-2*(k/16*16)-k%16:16);
    }
    int index(int x) const {
        if(kind==0)return x%2 ? x/2:-1;
        if(kind==1)return x-(m-k);
        if(x>=2*(k/16*16))return x>=m-k%16 ? k-k%16+(x-(m-k%16)):-1;
        return (x&16)? (x/32)*16+x%16:-1;
    }
    int apply(const vector<int>& f,vector<int>& addr) {
        // Pair the first k fixed ranks. On odd m one rank stays alone.
        int matches=0;
        for(int i=0;i<k;++i) {
            int y=f[fixed(i)],j=index(y);
            if(j>=0) {assert(other(j)==y && target[j]<0);target[j]=2*i+1;++matches;}
        }
        int free=0;
        for(int j=0;j<k;++j)if(target[j]<0) {
            while(free<k && index(f[fixed(free)])>=0)++free;
            assert(free<k);target[j]=2*(free++)+1;
        }
        addr.assign(m,-1);
        for(int i=0;i<k;++i) {
            addr[fixed(i)]=2*i;
            addr[other(i)]=target[i];
        }
        if(m%2)addr[kind==0?m-1:kind==1?k:2*(k/16*16)+k%16]=2*k;
        vector<int> check(m);
        for(int x:addr)assert(++check.at(x)==1);
        for(int i=0;i<k;++i)if(index(f[fixed(i)])>=0)
            assert(addr[f[fixed(i)]]==addr[fixed(i)]+1);
        return matches;
    }
};
