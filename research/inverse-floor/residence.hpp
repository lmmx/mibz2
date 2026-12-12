#pragma once
#include "single.hpp"
#include <limits>
namespace residence{
using namespace single;
// A job is a chain of observations. Each uncharged observation is a
// chance to get/refresh the line for free. Demand can bypass any cache.
struct Chain{
    V<u> rows;
    u lines=0,n=0,offers=0;
    static constexpr u free=1u<<31;
    u alloc(u bytes){
        u at=lines;lines+=(bytes+63)>>6;return at;
    }
    void see(u line,bool cost){
        assert(line<lines);rows.push_back(line|(cost?0:free));
        n+=cost;offers+=!cost;
    }
    u count()const{return rows.size();}
    bool cost(u i)const{return rows.at(i-1)<free;}
    u line(u i)const{return rows.at(i-1)&~free;}
};
// The model grants failed boundary tests and stack effects, and prices
// accepted decisions only. The unbound layout grants every intermediate
// scan address after the page access. The bound layout can cache a link
// at displacement zero. Perfect grants maps for every displacement too.
enum Kind{Page,Cached,Perfect};
struct Trace{
    Chain row[3];Source s;Machine tool;Encode e,sanity;
    V<u> ids,alt;
    u directory,strips,map,small,widecode,tail;
    u accepted=0,bad=0,pointed=0;
    void prepare(const Input&in,const Segments&g,const Weigh&w){
        for(auto&c:row)c={};
        accepted=bad=pointed=0;ids.clear();alt.clear();
        e.arrange(in,g,w,{});
        s.load(e,g);assert(tool.bind<Machine::Cached>(s,sanity));
        static_assert(sizeof(Encode::Stripe)==32&&sizeof(Machine::Wide)==24);
        directory=row[0].alloc(e.pages.size()*4);
        strips=row[0].alloc(e.p.size()*32);
        for(u j:{1u,2u}){
            small=row[j].alloc(tool.narrow.size()*4);
            widecode=row[j].alloc(tool.widecode.size()*24);
            tail=row[j].alloc(tool.tails.size()*12);
        }
        map=row[1].alloc(tool.map.v.size()*16);
        for(auto&v:e.p){
            auto k=tool.map.id(v.from);ids.push_back(k);
            assert((v.width==1)==(k<Machine::base));
            alt.push_back(0);
        }
    }
    void wide(u index,bool cost){
        auto a=widecode+index*24/64,z=widecode+(index*24+23)/64;
        for(u j:{1u,2u}){
            row[j].see(a,cost);
            if(z!=a)row[j].see(z,false);
        }
    }
    void observe(u x,u k,bool charge,bool lookup,bool revisit){
        // A free prefix scan cannot refresh the charged final line.
        // Charge the first access to each distinct required line here.
        row[0].see(directory+(x>>4)/16,charge&&!revisit);
        u begin=e.pages[x>>4]/2,end=k/2;
        for(u j=begin;j<end;j++)row[0].see(strips+j,false);
        row[0].see(strips+end,charge&&!revisit);
        if(lookup){
            row[1].see(map+x/256,charge);pointed+=charge;
        }
        auto index=ids[k];
        if(index<Machine::base){
            auto v=tool.narrow[index]&Machine::low;
            for(u j:{1u,2u}){
                row[j].see(small+index/16,charge&&!revisit);
                if(v>=Machine::extra){
                    u a=(v&0xfffff)*12;
                    row[j].see(tail+a/64,false);
                    if(a/64!=(a+11)/64)row[j].see(tail+(a+11)/64,false);
                }
            }
        }else wide(index-Machine::base,charge&&!revisit);
    }
    void close(u k){
        row[0].see(strips+k/2,false);
        wide(ids[k]-Machine::base,false);
    }
    void record(const Lap&l){
        auto root=e.leaves[0];auto&t=e.p[root];assert(t.cut==0);
        auto put=[&](auto&v){assert(e.put(v));};
        observe(t.from,root,false,false,false);put(t);
        u x=t.to,width=1;
        bool lookup=(tool.tails.at(sanity.leaves[0]).step&Machine::low)>=Machine::raw;
        bool revisit=false;
        for(;;){
            u k=e.find(x);auto&v=e.p[k];u d=x-v.from;
            assert(d<v.width);
            bool fit=width<=v.width-d;
            bool charge=fit&&k!=root;
            observe(x,k,charge,lookup,revisit);
            if(!fit){
                bad++;
                auto a=e.open.back();e.open.pop_back();
                auto&m=e.p[a.id];assert(m.donor==Encode::active);
                m.length=a.top-e.end;m.mass=e.c.paid-a.paid;
                m.to=x;m.donor=e.end;close(a.id);
                u key=tool.point(x);
                alt[a.id]=key<Machine::raw?key:Machine::fallback(x);
                x+=a.delta;
                width=e.open.empty()?1:e.p[e.open.back().id].width;
                lookup=bool(a.delta);
                // The bound machine can keep a failing directory key
                // across one or several zero-offset boundary closures.
                revisit=!a.delta;
                continue;
            }
            if(k==root){assert(width==1&&e.open.empty());break;}
            accepted++;revisit=false;assert(v.donor!=Encode::active);
            if(v.donor!=inf){
                assert(v.length<=e.end&&v.donor>=e.end&&v.width>1);
                e.end-=v.length;e.c.paid+=v.mass;e.c.cloned++;
                if(v.length)std::memcpy(e.output.data()+e.end,e.output.data()+v.donor,v.length);
                x=v.to+d;
                lookup=d||alt[k]>=Machine::raw;
            }else{
                if(v.width>width){
                    e.open.push_back({k,d,e.end,e.c.paid});width=v.width;v.donor=Encode::active;
                }
                put(v);x=v.to;
                u id=ids[k],link=id<Machine::base?tool.narrow.at(id):tool.widecode.at(id-Machine::base).step;
                if((link&Machine::low)>=Machine::extra)link=tool.tails.at(link&0xfffff).step;
                lookup=(link&Machine::low)>=Machine::raw;
            }
        }
        assert(!e.end&&e.c.paid==e.n&&e.output==l.decoded);
        assert(accepted+1==e.c.fresh+e.c.cloned);
        assert(tool.run<Machine::Cached>(sanity)&&sanity.output==e.output);
        assert(row[Page].n==2*row[Perfect].n);
        assert(row[Cached].n==row[Perfect].n+pointed);
    }
};
}
