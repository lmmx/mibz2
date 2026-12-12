#pragma once
#include "exchanges.hpp"
namespace payload {
inline u mul(u x,u y){
    u z=0;
    while(y){
        if(y&1)z^=x;
        x=(x<<1)^((0u-(x>>31))&poly);y>>=1;
    }
    return z;
}
// The map v -> v * x^(8k) modulo the generator. Independent of
// initial and final xor. Four tables per fixed segment length.
struct Action{
    std::array<std::array<u,256>,4> tab;
    u adjust;
    void setup(u k,u left,u right){
        u p=1,q=256;
        for(;k;k>>=1){if(k&1)p=mul(p,q);q=mul(q,q);}
        for(auto&v:tab){
            v[0]=0;
            for(u step=1;step<256;step*=2){
                for(u j=0;j<step;j++)v[step+j]=v[j]^p;
                p=(p<<1)^((0u-(p>>31))&poly);
            }
        }
        adjust=0;adjust=apply(left)^right;
    }
    u apply(u x)const{
        return adjust^tab[0][x&255]^tab[1][x>>8&255]^tab[2][x>>16&255]^tab[3][x>>24];
    }
};
struct Join{
    struct Effect{
        u syndrome,mask;
        bool operator<(const Effect&o)const{
            return syndrome!=o.syndrome?syndrome<o.syndrome:mask<o.mask;
        }
    };
    V<Flip> site;
    V<Effect> valid;
    V<Action> act;
    Action tail;
    u mass=0,count=0;
    void clear(){site.clear();valid.clear();count=mass=0;}
    // For each activated triple, the segment left of its old cut ends
    // at the next cut in that triple. A good mask gives one path.
    void enumerate(const Lap&l){
        assert(site.size()<=24);u m=site.size(),n=3*m;
        valid.clear();mass=0;count=0;
        if(!m){valid.push_back({0,0});return;}
        V<u> pos;
        for(auto&t:site)for(u x:t.pos)pos.push_back(x);
        std::sort(pos.begin(),pos.end());
        assert(std::adjacent_find(pos.begin(),pos.end())==pos.end());
        std::array<std::array<u,3>,24> cut{};
        for(u j=0;j<m;j++)for(u k=0;k<3;k++){
            auto x=site[j].pos[k];
            cut[j][k]=std::lower_bound(pos.begin(),pos.end(),x)-pos.begin();
        }
        u lo=pos.front(),end=pos.back();
        mass=end-lo;pos.push_back(end);
        act.resize(n);
        for(u i=0;i<n;i++)act[i].setup(pos[i+1]-pos[i],l.prefix[pos[i]],l.prefix[pos[i+1]]);
        tail.setup(u(l.decoded.size())-end,0,0);
        // No test of CRC before the one-path condition. The disabled
        // triple is identity, an enabled one is exactly (0 1 2).
        std::array<u,72> next{};
        std::iota(next.begin(),next.end(),1u);
        for(u i=0;i<(1u<<m);i++){
            u mask=i^(i>>1);
            if(i){
                u j=std::countr_zero(i);auto&v=cut[j];
                if(mask>>j&1){
                    next[v[0]]=v[1]+1;next[v[1]]=v[2]+1;next[v[2]]=v[0]+1;
                }else for(u k:v)next[k]=k+1;
            }
            u x=0,steps=0;
            while(x<n){x=next[x];++steps;}
            if(steps!=n)continue;
            ++count;
            x=0;u crc=l.prefix[lo];
            while(x<n){
                x=next[x];
                crc=act[x-1].apply(crc);
            }
            u change=tail.apply(crc^l.prefix[end]);
            if(!i)assert(!change);
            valid.push_back({change,mask});
        }
        std::sort(valid.begin(),valid.end());
    }
};
// Match equal effects from the two halves. Each effect is already
// shifted to the end of the full answer. No frequency assumption.
struct Meeting{
    struct Masks {u a,b;};
    Join half[2];
    V<Masks> matches;
    bool choose(const Survey&v,const Lap&l,u limit,bool fixed){
        half[0].clear();half[1].clear();matches.clear();
        u last=inf,mid=l.decoded.size()/2;
        for(u id=v.flips.size();id>0;){
            auto&t=v.flips[--id];
            if(t.delta||(fixed&&!t.fixed)||t.stop>last)continue;
            u s=t.left()>=mid;
            if(!s&&t.right()>=mid)continue;
            if(half[s].site.size()==limit)continue;
            half[s].site.push_back(t);last=t.first;
            if(half[0].site.size()==limit&&half[1].site.size()==limit)return true;
        }
        return false;
    }
    void meet(const Lap&l){
        for(auto&v:half)v.enumerate(l);
        auto&v=half[1].valid;auto j=v.begin();
        for(auto x:half[0].valid){
            while(j!=v.end()&&j->syndrome<x.syndrome)++j;
            for(auto k=j;k!=v.end()&&k->syndrome==x.syndrome;k++)
                if(x.mask||k->mask)matches.push_back({x.mask,k->mask});
        }
    }
    V<Flip> expand(Masks m)const{
        V<Flip> a;
        for(u j=0;j<2;j++){
            u bits=j?m.b:m.a;
            while(bits){
                u i=std::countr_zero(bits);bits&=bits-1;
                a.push_back(half[j].site[i]);
            }
        }
        std::sort(a.begin(),a.end(),[](auto&x,auto&y){return x.first<y.first;});
        return a;
    }
    V<Flip> prefer(const Block&z,const Lap&l)const{
        V<Flip> best;std::array<u,3> score{};
        for(auto m:matches){
            auto a=expand(m);u first=inf;
            for(auto&t:a)first=std::min(first,t.left());
            std::array<u,3> candidate{u(10*first<l.decoded.size()-100),a[0].bit(z),inf-first};
            if(best.empty()||candidate>score){score=candidate;best=std::move(a);}
        }
        return best;
    }
};
struct Audit{
    u differing=0,changed_len=0,first=inf,last=0,footprint=0,letters=0,byte=inf,raw=inf;
    u codes=0,words=0,lines=0,chars=0,changed=0;
    void apply(const Block&z,const Lap&l,const V<Flip>&selected,const Bytes&data,Bytes&out,Lap&alt){
        assert(!selected.empty());*this=Audit{};
        Bytes t=z.l;V<u> syms=z.symbol;
        Front f=z.used;u i=0;
        for(auto&a:selected){
            assert(i<=a.first&&!a.delta);
            while(i<a.first){f.rank(z.l[z.runs[i].x]);++i;}
            a.write(z,syms,t,f);
            while(i<a.stop){f.rank(z.l[z.runs[i].x]);++i;}
            letters+=3;codes+=a.cost;
        }
        z.encode(out,syms);
        u group=inf,line=inf,word=inf;
        for(u j=0;j<z.symbol.size();j++)if(syms[j]!=z.symbol[j]){
            ++changed;
            changed_len+=z.book(j).len[syms[j]]!=z.book(j).len[z.symbol[j]];
            if(j/50!=group){++chars;group=j/50;}
        }
        assert(changed==codes&&codes<=5*selected.size());
        for(u j=z.beg;j<z.end;j++){
            if(((out[j>>3]^data[j>>3])>>(7-(j&7)))&1){
                ++differing;last=j-z.beg;first=std::min(first,last);
                if((j>>9)!=line){++lines;line=j>>9;}
                if((j>>6)!=word){++words;word=j>>6;}
            }
        }
        assert(differing&&first>=selected.front().bit(z));
        Cursor r{out,z.start};assert(r.marker());
        Block v;v.parse(r);
        assert(v.start==z.start&&v.beg==z.beg&&v.end==z.end);
        assert(v.crc==z.crc&&v.p==z.p&&v.used==z.used&&v.which==z.which);
        assert(v.symbol==syms&&v.l==t&&v.runs.size()==z.runs.size());
        if(!changed_len)assert(v.bits==z.bits);
        for(u j=0;j<v.runs.size();j++)assert(v.runs[j].w==z.runs[j].w);
        std::array<int,256> hist{};
        for(u j=0;j<z.n;j++){++hist[z.l[j]];--hist[v.l[j]];}
        for(int k:hist)assert(!k);
        alt.trace(v);
        assert(alt.decoded.size()==l.decoded.size());
        for(u j=0;j<l.decoded.size();j++)if(l.decoded[j]!=alt.decoded[j]){
            byte=std::min(byte,j);++footprint;
        }
        for(u j=0;j<z.n;j++)if(l.raw[j]!=alt.raw[j]){raw=j;break;}
        assert(byte!=inf&&raw!=inf);
    }
};
}
