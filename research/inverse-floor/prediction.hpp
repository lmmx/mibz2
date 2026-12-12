#pragma once
#include "branch.hpp"
#include <bit>
#ifdef __BMI2__
#include <immintrin.h>
#endif
namespace predict {
using namespace branch;
using Bytes=V<byte_t>;
struct Band{u base,width;};
struct Drop{u rank,first,width;};
struct Stanza{u at,base,end,leaves,drops;};
struct BranchFrame{u at,start,next,p;};
struct Trace{
    V<u> next,probe;
    u copied=0;
    explicit Trace(u n,u m=0):next(n,none),probe(m,none){}
};
struct Bits {
    V<uint64_t> bits;
    V<u> sums;
    u step;
    explicit Bits(u h):bits((h+63)/64,~uint64_t(0)),sums(bits.size()+1),step(bit_floor(u(bits.size()))){
        for(u i=1;i<sums.size();i++)sums[i]=64*(i&-i);
        // Unused high bits are beyond every possible digit.
    }
    u select(u d,bool erase){
        u p=0;
        for(u i=step;i;i>>=1){
            u q=p+i;
            if(q<sums.size()&&sums[q]<=d){p=q;d-=sums[q];}
        }
        assert(p<bits.size()&&d<u(popcount(bits[p])));
        auto mask=bits[p];
#ifdef __BMI2__
        uint64_t q=_pdep_u64(uint64_t(1)<<d,mask);
#else
        while(d--)mask&=mask-1;
        uint64_t q=mask&-mask;
#endif
        u id=64*p+countr_zero(q);
        if(erase){
            bits[p]^=q;
            for(u i=p+1;i<sums.size();i+=i&-i)--sums[i];
        }
        return id;
    }
};
struct Prediction{
    const Builder&b;
    const Graph&g;
    V<u> def,dest,depth,first;
    V<Band> bands;
    V<Drop> code;
    V<Stanza> action;
    u events=0,tax=0,cycles=0,peak=0,longest=0;
    explicit Prediction(const Builder&b_):b(b_),g(b.g),def(g.node.size(),none),dest(g.arc.size()),depth(g.node.size()),first(g.arc.size(),none){
        for(u i=0;i<g.node.size();i++){
            auto&v=g.node[i];
            u best=v.begin;
            for(u j=v.begin;j<v.end;j++){
                auto&x=g.arc[j];auto&y=g.arc[best];
                if(x.width>y.width||(x.width==y.width&&x.a<y.a))best=j;
            }
            def[i]=best;
            for(u j=v.in;j<v.past;j++)dest[g.incoming[j]]=i;
        }
        V<u> seen(def.size(),none);
        for(u i=0;i<def.size();i++)if(seen[i]==none){
            u j=i;
            while(seen[j]==none){seen[j]=i;j=dest[def[j]];}
            if(seen[j]!=i)continue;
            u h=j;
            for(u q=dest[def[j]];q!=j;q=dest[def[q]]){
                auto&x=g.arc[def[q]];auto&y=g.arc[def[h]];
                if(x.width<y.width||(x.width==y.width&&g.node[q].lo<g.node[h].lo))h=q;
            }
            ++cycles;tax+=g.arc[def[h]].width;def[h]=none;
        }
        for(u i=0;i<g.arc.size();i++){
            auto&e=g.arc[i];if(def[e.source]==i)continue;
            first[i]=events;events+=e.width;
        }
        form();
    }
    void form(){
        array<u,256> cur{};
        V<BranchFrame> st;
        u born=0,cut=0;
        for(u root=0;root<def.size();root++)if(def[root]==none){
            st.push_back({root,0,g.node[root].in,0});
            while(!st.empty()){
                auto&f=st.back();
                auto&v=g.node[f.at];
                if(f.next<v.past){
                    u j=g.incoming[f.next++];
                    auto&e=g.arc[j];
                    u start=f.p;f.p+=e.width;
                    if(first[j]==none){
                        depth[e.source]=depth[f.at]+b.pool[e.word].len;
                        longest=max(longest,depth[e.source]);
                        st.push_back({e.source,start,g.node[e.source].in,start});
                    }else{
                        bands.push_back({first[j],e.width});
                        born+=e.width;
                    }
                    continue;
                }
                assert(f.p==f.start+v.hi-v.lo&&f.p==born-cut);
                peak=max(peak,f.p);
                for(u j=v.begin;j<v.end;j++)cur[g.arc[j].a]=first[j];
                u digit=f.start;
                for(u j=v.left;j<=v.right;j++){
                    auto&t=b.l[j];u m=min(v.hi,t.last)-max(v.lo,t.first);
                    auto&a=cur[t.a];
                    if(a==none)digit+=m;
                    else{
                        code.push_back({digit,a,m});
                        a+=m;cut+=m;
                    }
                }
                assert(digit==born-cut);
                action.push_back({f.at,f.start,f.p,u(bands.size()),u(code.size())});
                st.pop_back();
            }
            assert(born==cut);
        }
        assert(born==events&&action.size()==g.node.size());
    }
    // Optional dense probe is solely a verifier for all possible marks.
    // A single late mark uses at most one extra rank query.
    Trace scan(bool probe,u at=none,u ordinal=0,u* leaf=nullptr)const{
        Trace result(events,probe?g.mass:0);
        V<u> stack(peak);
        u n=0,drop=0,spawn=0;
        for(auto x:action){
            while(spawn<x.leaves){
                auto h=bands[spawn++];
                for(u i=0;i<h.width;i++)stack[n++]=h.base+i;
            }
            assert(n==x.end);
            if(probe)copy(stack.begin()+x.base,stack.begin()+n,result.probe.begin()+g.node[x.at].base);
            if(x.at==at)*leaf=stack[x.base+ordinal];
            u p=x.base,d=p;
            auto retain=[&](u width){
                if(d!=p&&width){
                    memmove(stack.data()+d,stack.data()+p,width*sizeof(u));
                    result.copied+=width;
                }
                d+=width;p+=width;
            };
            while(drop<x.drops){
                auto j=code[drop++];
                assert(j.rank>=d);
                retain(j.rank-d);
                assert(p+j.width<=n);
                for(u i=0;i<j.width;i++){
                    u from=stack[p++];
                    result.next[from]=j.first+i;
                }
            }
            retain(n-p);
            n=d;
        }
        assert(n==0&&drop==code.size());
        return result;
    }
    Trace unrank(bool probe,u at=none,u ordinal=0,u* leaf=nullptr)const{
        V<u> values;
        values.reserve(events);
        for(auto x:bands)for(u j=0;j<x.width;j++)values.push_back(x.base+j);
        Bits select(events);
        Trace result(events,probe?g.mass:0);
        u count=0;
        for(auto x:action){
            if(probe)for(u d=x.base;d<x.end;d++)result.probe[g.node[x.at].base+d-x.base]=values[select.select(d,false)];
            if(x.at==at)*leaf=values[select.select(x.base+ordinal,false)];
            while(count<x.drops){
                auto y=code[count++];
                for(u j=0;j<y.width;j++){
                    u p=select.select(y.rank,true);
                    assert(p<events);
                    result.next[values[p]]=y.first+j;
                }
            }
        }
        assert(count==code.size());
        return result;
    }
};
struct Spelling{
    const Prediction&z;
    const V<u>&next;
    V<u> which,len,base,required;
    Bytes lf;
    uint64_t full=0;
    u chunk=0,longest=0,weight=0,frozen=0;
    explicit Spelling(const Prediction&z_,const V<u>&links):z(z_),next(links),which(z.events),len(z.events),base(z.g.arc.size(),none),required(z.g.arc.size()){
        for(u i=0;i<z.g.arc.size();++i)if(z.first[i]!=none){
            auto&e=z.g.arc[i];
            fill_n(which.begin()+z.first[i],e.width,i);
            full+=z.depth[z.dest[i]]+z.b.pool[e.word].len;
        }
        for(u j=0;j<z.events;j++){
            assert(next[j]<z.events);
            u i=which[j];
            auto&e=z.g.arc[i];
            u a=z.dest[i],t=z.g.arc[which[next[j]]].source;
            assert(z.depth[a]>=z.depth[t]);
            len[j]=z.depth[a]-z.depth[t]+z.b.pool[e.word].len;
            required[i]=max(required[i],len[j]);
            weight+=len[j];chunk+=(len[j]+31)/32;
            longest=max(longest,len[j]);
        }
        for(u i=0;i<z.g.arc.size();++i)if(required[i]){
            base[i]=lf.size();u step=i;
            while(lf.size()<base[i]+required[i]){
                assert(step!=none);
                z.b.emit_lf(z.g.arc[step].word,lf);
                step=z.def[z.dest[step]];
            }
            assert(lf.size()==base[i]+required[i]);
        }
        frozen=z.b.n-weight;assert(z.b.stats.back().weighted==weight);
    }
    Bytes answer(Position p,u at,u id)const{
        auto&b=z.b;
        Bytes period;
        if(at==none){
            for(auto&c:b.circuits)if(c.root<=p.row&&p.row<c.root+c.width){
                for(u word:c.words)b.emit_lf(word,period);
                break;
            }
        }else{
            u start=next[id],x=start;
            u y=z.g.arc[which[start]].source;
            assert(z.depth[at]>=z.depth[y]);p.shift+=z.depth[at]-z.depth[y];
            do{
                auto from=lf.begin()+base[which[x]];
                period.insert(period.end(),from,from+len[x]);
                x=next[x];assert(period.size()<=b.n);
            }while(x!=start);
        }
        assert(!period.empty());
        Bytes result(b.n);u j=(period.size()-p.shift%period.size())%period.size();
        for(auto i=result.rbegin();i!=result.rend();++i){
            *i=period[j];if(++j==period.size())j=0;
        }
        return result;
    }
};
}
