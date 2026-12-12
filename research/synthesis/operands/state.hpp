#pragma once
#include "census.hpp"
namespace receipt {
struct Accounting {
    int need[8]{1},base[9]{},rounded[9]{};
    Byte count[256]{};
    void fit(const Ceiling &p){
        int tails[8][8]{};
        for(int w=0;w<=7;w++){
            tails[0][w]=1;
            for(int r=1;r<=7;r++)
                for(int d=1;d<=w;d++)tails[r][w]+=p.n[d]*tails[r-1][w-d];
        }
        for(auto &v:p.t)for(int r=1;r<=7;r++){
            int a=0;
            for(int d=1;d<=7;d++)a+=(v.by[d]-v.by[d-1])*tails[r-1][7-d];
            need[r]=max(need[r],a);
        }
        for(int i=0;i<8;i++){
            base[i+1]=base[i]+need[i];
            rounded[i+1]=rounded[i]+((need[i]+7)&~7);
            if(rounded[i+1]<=256)
                for(int j=rounded[i];j<rounded[i+1];j++)count[key(j)]=i;
        }
    }
    static int key(int n){return (n&128)|((n&7)<<4)|((n>>3)&15);}
};
struct Effect {
    int exit=-1;
    int hits=0;
    U value=0;
    U correction=0;
    int ends=0;
    bool operator==(const Effect&)const=default;
};
inline Effect descent(const Ceiling &z,int p,int key) {
    int start=p;
    Effect v;
    for(int i=6;i>=0;i--){
        int a=z.t[p].child[(key>>i)&1];
        if(a==-1)return v;
        if(a>=0){p=a;continue;}
        int ord=-2-a;
        int c=z.live[ord];
        v.value|=U(c)<<(8*v.hits);
        v.correction|=U(!v.hits?ord-z.t[start].lo:c)<<(8*v.hits);
        v.ends|=1<<(6-i);
        v.hits++;
        p=z.root;
    }
    v.exit=p;
    return v;
}
struct Operators {
    Byte state[2][256]{};
    Byte low[256]{},height[256]{};
    Byte perm[256]{};
    U tuple[32][256]{};
    Byte next[256][16]{},give[256][16]{};
    int representative[32]{},nclass[2]{};
    Accounting charges;
    int used=0;
    void construct(const Ceiling &q) {
        assert(q.needed<=16&&q.root==0);
        charges.fit(q);
        assert(charges.rounded[8]<=256);
        for(size_t i=0;i<q.live.size();i++)perm[i]=q.live[i];
        for(int a=0;a<2;a++){
            auto &v=q.sizes[a];
            // Always give root the first column under either predecessor.
            for(int pass=0;pass<2;pass++)for(auto &g:v)if(!g.empty()&&int(g.front()!=q.root)==pass){
                for(int j=0;j<(int)g.size();j++){
                    if(j%8==0)representative[16*a+nclass[a]++]=g[j];
                    int k=g[j],s=(nclass[a]-1)|((j%8)<<4);
                    state[a][k]=s;
                    low[s+128*a]=q.t[k].lo;
                    height[s+128*a]=q.t[k].depth;
                }
            }
            assert(nclass[a]==q.compact[a]&&state[a][0]==0);
        }
        for(int a=0;a<2;a++)for(int j=0;j<nclass[a];j++){
            int col=j+16*a;
            int p=representative[col],done[8]{};
            map<pair<int,U>,int> assigned;
            for(int key=0;key<128;key++){
                Effect v=descent(q,p,key);
                int g=v.hits;
                auto [it,fresh]=assigned.emplace(make_pair(g,v.correction),0);
                if(fresh){
                    int index=done[g]++;
                    assert(index<charges.need[g]);
                    int k=charges.key(charges.rounded[g]+index);
                    it->second=k;
                    tuple[col][k]=v.correction|(U(g)<<56);
                    used++;
                }
                next[128*a+key][j]=v.exit<0?128:state[key&1][v.exit];
                give[128*a+key][j]=it->second;
            }
        }
    }
    // key includes the last preceding raw bit. s uses only seven low bits.
    inline U operate(Byte s,Byte key,Byte &out) const {
        out=next[key][s&15];
        return spell(s|(key&128),give[key][s&15]);
    }
    inline U spell(Byte s,Byte token) const {
        U z=tuple[(s&15)+16*(s>>7)][token];
        return (z&~U(255))|perm[Byte(z+low[s])];
    }
};
inline void verify(const Ceiling &q,const Operators &f,I &steps) {
    for(int a=0;a<2;a++)for(int p=0;p<(int)q.t.size();p++){
        if(q.t[p].bit>=0&&q.t[p].bit!=a)continue;
        Byte s=f.state[a][p];
        assert(f.low[s+128*a]==q.t[p].lo&&f.height[s+128*a]==q.t[p].depth);
        for(int k=0;k<128;k++){
            Effect v=descent(q,p,k);
            Byte exit,raw=k+128*a;
            U z=f.operate(s,raw,exit);
            int n=z>>56;
            assert(n==v.hits);
            assert(n==f.charges.count[f.give[raw][s&15]]);
            assert(_bzhi_u64(z,8*n)==v.value);
            assert(exit==(v.exit<0?128:f.state[k&1][v.exit]));
            steps++;
        }
    }
}
} // namespace receipt
