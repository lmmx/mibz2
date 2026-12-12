#pragma once
#include "../diagonal/test.hpp"
#include "stops.hpp"
#include "chain_read.hpp"
#include <chrono>
namespace own {
using namespace chains;
using Clock=std::chrono::steady_clock;
inline uint64_t ns(Clock::time_point t){
    return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-t).count();
}
inline V<u> inputs(const Column&c){
    V<u> input;
    for(auto t:c.runs)input.push_back(u(t.len)<<8|t.symbol);
    return input;
}
// All inactive components are excluded from this full-lap experiment.
// On a switch to inactive mass use the original column as the base.
struct Seed{
    Net g;Pin mark;
    V<byte_t> data;
    u k=0,final=0,empty=0,patches=0,splits=0;
    uint64_t probes=0;
    Seed(const Column&c,const Builder&b,const diag::Plan&plan){
        assert(!plan.unfinished);
        k=b.stats.back().weighted==u(c.n)?b.k:0;
        final=plan.output;
        Net original;
        if(!k){
            std::array<u,256> freq{},id{};
            for(auto t:c.runs)freq[t.symbol]+=t.len;
            for(u a=0;a<256;++a)if(freq[a]){
                id[a]=original.a.size();
                original.a.push_back({0,0,freq[a],1,original.mass,a+1,a});
                original.mass+=freq[a];
            }
            original.v.push_back({0,original.mass,0,u(original.a.size()),0,0});
            for(auto t:c.runs)original.emit(original.v[0],id[t.symbol],t.len);
        } else original=Net(b);
        struct Point{u key,node,off;};
        auto carry=[&](u row)->Point{
            if(!k)return {row,0,0};
            Position m{row,0};
            for(u i=0;i<k;++i){
                for(auto x:b.moves[i]){
                    ++probes;
                    if(m.row>=x.lo&&m.row<x.hi){
                        m.row=x.to+(m.row-x.lo);m.shift+=x.delay;break;
                    }
                }
            }
            auto it=std::upper_bound(b.g.node.begin(),b.g.node.end(),m.row,[](u w,const State&v){return w<v.lo;});
            assert(it!=b.g.node.begin());--it;assert(m.row<it->hi);
            return {it->base+(m.row-it->lo),u(it-b.g.node.begin()),u(m.shift)};
        };
        auto p=carry(c.primary);
        mark={p.node,p.key-original.v[p.node].base,p.off};
        struct Edit {u key,off,n;byte_t c;};
        V<Edit> edit;
        for(auto x:plan.edits){
            auto q=carry(x.row);
            if(q.key==p.key&&q.off<p.off)mark.shift=mark.shift+u(x.copies)-1;
            edit.push_back({q.key,q.off,u(x.copies),byte_t(x.value)});
        }
        patches=edit.size();
        std::sort(edit.begin(),edit.end(),[](auto a,auto b){
            return a.key<b.key||(a.key==b.key&&a.off<b.off);
        });
        g.mass=original.mass;
        g.v=original.v;
        u h=0;
        V<byte_t> w;
        V<u> cur(original.a.size()),rem;
        for(u v=0;v<g.v.size();++v){
            auto&z=original.v[v];
            g.v[v].in=g.a.size();
            for(u j=z.in;j<z.past;++j){
                auto e=original.a[j];
                cur[j]=g.a.size();
                w.clear();b.emit_lf(e.old,w);std::reverse(w.begin(),w.end());
                assert(w.size()==e.len);
                u i=e.slot,end=e.slot+e.width;
                while(i<end){
                    u start=data.size(),last=i;
                    if(h<edit.size()&&edit[h].key==i){
                        u pos=0;
                        while(h<edit.size()&&edit[h].key==i){
                            auto a=edit[h++];
                            assert(pos<=a.off&&a.off<w.size()&&w[a.off]==a.n);
                            data.insert(data.end(),w.begin()+pos,w.begin()+a.off);
                            data.insert(data.end(),a.n,a.c);
                            pos=a.off+1;
                        }
                        data.insert(data.end(),w.begin()+pos,w.end());++i;
                    }else{
                        i=h<edit.size()?std::min(end,edit[h].key):end;
                        data.insert(data.end(),w.begin(),w.end());
                    }
                    assert(i>last);
                    u len=data.size()-start;
                    empty+=!len;
                    g.a.push_back({e.from,e.to,i-last,len,last,start,e.key});
                    rem.push_back(i-last);
                }
            }
            g.v[v].past=g.a.size();
        }
        splits=g.a.size()-original.a.size();
        assert(h==edit.size());
        for(u v=0;v<g.v.size();++v){
            auto&z=original.v[v];auto&t=g.v[v];t.out=t.end=g.r.size();
            for(u i=z.out;i<z.end;++i){
                auto x=original.r[i];
                auto&q=cur[x.id];
                while(x.width){
                    u take=std::min(rem[q],x.width);assert(take);
                    g.emit(t,q,take);x.width-=take;
                    if(!(rem[q]-=take))++q;
                }
            }
        }
        uint64_t area=0;
        for(auto x:g.a)area+=uint64_t(x.len)*x.width;
        assert(area==final);
    }
};
}
