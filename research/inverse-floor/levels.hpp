#pragma once
#include "arising.hpp"
#include <bit>
namespace levels {
using namespace arising;
using Stripe=Encode::Stripe;
struct Cutset{
    // For each maximum store the nearest forbidden companion
    // that is hardest to separate, i.e. the largest left endpoint.
    V<u> lo;
    u equal=0;
    void add(u a,u b){
        assert(a<=b&&a);
        if(a==b){equal++;return;}
        if(b>=lo.size())lo.resize(b+1);
        lo[b]=std::max(lo[b],a);
    }
    V<std::pair<u,u>> solve()const{
        V<std::pair<u,u>> v;
        u last=0;
        // Each required separation admits integer thresholds in (a,b].
        // Use the cut immediately before b.
        for(u b=1;b<lo.size();b++)if(lo[b]&&lo[b]>=last){
            v.emplace_back(lo[b],b);last=b;
        }
        for(u b=1;b<lo.size();b++){
            if(lo[b]){
                auto z=std::upper_bound(v.begin(),v.end(),lo[b],
                    [](u x,auto t){return x<t.second;});
                assert(z!=v.end()&&z->second<=b);
            }
        }
        return v;
    }
    void merge(const Cutset&q){
        equal+=q.equal;
        for(u j=1;j<q.lo.size();j++)if(q.lo[j])add(q.lo[j],j);
    }
};
struct Meter{
    struct Info{
        u back=0,raw=0,ready=0,mass=0,length=0,layer=0,count=0,flow=0;
    };
    struct Scope{u id,delta,inside;};
    struct Ref{u id,start,layer,verified;};
    V<u> which,seq;
    V<Info> state;
    V<Scope> stack;
    V<Ref> refs;
    V<std::pair<u,u>> arcs; // parent, child
    V<u> close;
    u done=0,pos=0,cut=0,claims=0,longest=0,links=0,shared=0,
      twins=0,hits=0,wtop=0,ltop=0,weight=0;
    Cutset widths,lengths;
    std::array<u,128> heights{};
    void run(const V<Stripe>&p,const V<u>&order,u threshold=8){
        done=pos=claims=longest=links=shared=twins=hits=wtop=ltop=weight=0;
        cut=threshold;
        stack.clear();refs.clear();arcs.clear();close.clear();seq.clear();which.clear();
        heights={};widths={};lengths={};state.assign(p.size(),{});
        for(u k=0;k<p.size();k++){
            assert(p[k].from==which.size());
            which.insert(which.end(),p[k].width,k);
        }
        u raw=which.size();seq.resize(raw);
        auto add=[&](u k,u w){
            auto&v=state[k];auto&t=p[k];
            auto d=stack.empty()?inf:stack.back().id;
            if(d!=inf)assert(t.width>p[d].width);
            arcs.push_back({d,k});v.count+=w;
        };
        auto literal=[&](u k){
            assert(done<raw);
            seq[done++]=k;pos+=p[k].times;claims++;
        };
        Bytes seen(p.size());
        for(auto first:order){
            assert(p[first].width==1&&p[first].cut!=inf&&stack.empty());
            assert(!seen[first]++);
            literal(first);
            u x=p[first].to;
            for(;;){
                assert(x<raw);
                u k=which[x];auto&t=p[k];auto&z=state[k];
                u off=x-t.from,w=stack.empty()?1:p[stack.back().id].width;
                if(w>t.width-off){
                    auto d=stack.back();stack.pop_back();
                    auto&a=state[d.id];
                    assert(a.ready==inf);
                    a.ready=x+1;a.mass=done-a.raw;a.length=pos-a.back;
                    a.layer=d.inside+1;
                    assert(a.mass&&(!d.inside||a.length>cut));
                    if(!stack.empty())stack.back().inside=std::max(stack.back().inside,d.inside);
                    close.push_back(d.id);x+=d.delta;continue;
                }
                if(t.cut!=inf){assert(stack.empty());break;}
                assert(z.ready!=inf);
                if(z.ready){
                    add(k,w);hits++;
                    if(z.length>cut){
                        if(!stack.empty())stack.back().inside=std::max(stack.back().inside,z.layer);
                        refs.push_back({k,pos,z.layer,0});
                    }
                    pos+=z.length;
                    assert(z.raw+z.mass<=done&&done+z.mass<=raw);
                    std::memcpy(seq.data()+done,seq.data()+z.raw,z.mass*sizeof(u));
                    done+=z.mass;x=z.ready-1+off;
                }else{
                    assert(!seen[k]++);
                    if(t.width>w){
                        add(k,w);
                        z.back=pos;z.raw=done;z.ready=inf;
                        stack.push_back({k,off,0});
                    }else assert(!off);
                    literal(k);x=t.to;
                }
            }
        }
        assert(done==raw&&claims==p.size());
        // Independently expand the grammar from roots downward.
        // First and later calls each occur once in the short body.
        V<V<u>> body(p.size());
        for(auto [d,k]:arcs){
            if(d==inf)state[k].flow++;
            else body[d].push_back(k);
        }
        for(auto it=close.rbegin();it!=close.rend();++it){
            auto d=*it;
            auto&v=state[d];assert(v.flow==p[d].width&&v.count==v.flow);
            for(u k:body[d])state[k].flow+=v.flow;
        }
        // Replay all individual positions without compressed hops.
        u y=0;
        seen.assign(raw,0);
        for(auto first:order){
            u x=p[first].from;
            do{
                assert(!seen[x]++&&seq[y++]==which[x]);
                auto&t=p[which[x]];
                x=t.to+x-t.from;
            }while(p[which[x]].cut==inf);
        }
        assert(y==raw);
        // Independent levels and all physical donor dependencies.
        for(auto&r:refs){
            u layer=1;
            auto&z=state[r.id];u t=p[r.id].width;
            u end=z.back+z.length;
            assert(end<=r.start);
            auto v=std::lower_bound(refs.begin(),refs.end(),z.back,
                        [](auto a,u x){return a.start<x;});
            if(v!=refs.begin())assert(v[-1].start+state[v[-1].id].length<=z.back);
            while(v!=refs.end()&&v->start<end){
                u w=p[v->id].width,d=state[v->id].length;
                assert(w>t&&v->verified&&v->start+d<=end&&d<=z.length);
                links++;layer=std::max(layer,v->verified+1);
                shared+=std::bit_width(w)==std::bit_width(t);
                twins+=d==z.length;
                widths.add(t,w);lengths.add(d,z.length);
                ++v;
            }
            assert(layer==r.layer&&layer<heights.size());
            longest=std::max(longest,layer);heights[layer]++;
            r.verified=layer;
            wtop=std::max(wtop,t);ltop=std::max(ltop,z.length);
            weight+=z.length;
        }
        assert(!widths.equal&&lengths.equal==twins);
    }
};
}
