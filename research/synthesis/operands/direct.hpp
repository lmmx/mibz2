#pragma once
#include "pareto.hpp"
#include "encoded.hpp"
namespace receipt {
// A bank is a common dictionary for profiles dominated by its componentwise
// maxima. Each record holds a first ordinal *relative* to the prefix, then
// a tuple of whole symbols with no reference to any continuation.
struct Bank {
    U tuple[256]{};
    int start[128]{};
    void populate(const Profile &bound,const Ceiling &q,const Accounting &c){
        int index[8]{};
        // One marker and the exact complete bits of the later symbols.
        // A completion tuple appears once because the code is prefix-free.
        for(int key=1;key<128;key++){
            int w=31-__builtin_clz(unsigned(key)),p=0,n=1;
            U value=0;
            for(int i=w-1;i>=0;i--){
                p=q.t[p].child[(key>>i)&1];
                if(p==-1)break;
                if(p<0){
                    value|=U(q.live[-2-p])<<(8*n++);
                    p=0;
                }
            }
            if(p!=0)continue;
            start[key]=c.rounded[n]+index[n];
            for(int j=0;j<bound[7-w];j++){
                int token=c.key(start[key]+j);
                assert(token<256);
                tuple[token]=value|j|(U(n)<<56);
            }
            index[n]+=bound[7-w];
        }
        for(int i=1;i<=7;i++)assert(index[i]<=c.need[i]);
    }
};
struct Binding {
    Accounting c;
    vector<Bank> bank;
    Byte choice[256]{};
    int occupied=0;
    void fill(const Capacity &cap,const Capacity::Solution &s,const Ceiling &z,const Machine &m) {
        Profile demand{};
        for(auto x:s.bank)demand=join(demand,cap.demand(x));
        for(int i=0;i<8;i++){
            int n=i==0?1:demand[i];
            c.need[i]=n;
            c.rounded[i+1]=c.rounded[i]+((n+7)&~7);
            for(int k=c.rounded[i];k<c.rounded[i+1];k++)c.count[c.key(k)]=i;
        }
        assert(c.rounded[8]==s.least);
        bank.resize(s.bank.size());
        for(size_t i=0;i<bank.size();i++)bank[i].populate(s.bank[i],z,c);
        occupied=s.least*s.bank.size();
        for(int a=0;a<2;a++)for(int p=0;p<int(z.t.size());p++){
            if(z.t[p].bit>=0&&a!=z.t[p].bit)continue;
            int j=find_if(s.bank.begin(),s.bank.end(),[&](auto &v){return fits(z.t[p].by,v);})-s.bank.begin();
            assert(j<int(s.bank.size()));
            choice[m.state[a][p]+128*a]=j;
        }
    }
    // A separate construction of every action with no map insertion.
    void check(const Ceiling &z,Machine &m,I &steps)const{
        for(int a=0;a<2;a++)for(int p=0;p<int(z.t.size());p++){
            if(z.t[p].bit>=0&&a!=z.t[p].bit)continue;
            int active=m.state[a][p]+128*a;
            auto &t=bank[choice[active]];
            for(int key=0;key<128;key++) {
                auto v=descent(z,p,key);
                int k=0;
                if(v.hits){
                    int first=__builtin_ctz(v.ends)+1,last=32-__builtin_clz(v.ends);
                    int width=last-first;
                    int later=(1<<width)|_bzhi_u32(key>>(7-last),width);
                    k=c.key(t.start[later]+Byte(v.correction));
                }
                U payload=t.tuple[k];
                assert(int(payload>>56)==v.hits&&c.count[k]==v.hits);
                assert(_bzhi_u64(payload,56)==v.correction);
                if(v.hits){
                    U val=(payload&~U(255))|m.perm[Byte(payload+m.low[active])];
                    assert(_bzhi_u64(val,56)==v.value);
                }
                auto &cell=m.give[key+128*a][active&15];
                if(m.representative[16*a+(active&15)]==p)cell=k;
                else assert(cell==k);
                steps++;
            }
        }
    }
};
} // namespace receipt
