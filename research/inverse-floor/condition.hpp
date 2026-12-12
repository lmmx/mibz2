#pragma once
#include "recurrence.hpp"
namespace chains {
struct Lift{
    Net h;
    V<u> site;
    Pin pin;
    size_t extra=0;
    explicit Lift(const Net&g,Pin p):site(g.a.size()){
        h.mass=g.mass;
        for(u j=0;j<g.v.size();++j){
            auto&v=g.v[j];
            for(u i=v.in;i<v.past;i++){
                auto&e=g.a[i];
                site[i]=h.v.size();
                h.v.push_back({e.slot,e.width,0,0,0,0});
                assert(e.to==j&&e.slot>=v.base&&e.slot+e.width<=v.base+v.width);
                if(p.at==j&&p.pos+v.base>=e.slot&&p.pos+v.base<e.slot+e.width)
                    pin={site[i],p.pos+v.base-e.slot,p.shift};
            }
        }
        assert(h.v.size()==g.a.size()&&((p.at==none)==(pin.at==none)));
        V<Packet> temp;
        V<u> id(g.a.size(),none);
        for(auto&v:g.v){
            u r=v.out,used=0;
            for(u i=v.in;i<v.past;i++){
                u from=site[i];
                auto&z=h.v[from];
                z.out=z.end=h.r.size();
                u w=z.width;
                while(w){
                    auto y=g.r[r];u f=y.id;
                    u count=min(w,y.width-used);
                    w-=count;used+=count;
                    if(id[f]==none||temp[id[f]].from!=from){
                        id[f]=temp.size();
                        temp.push_back({from,site[f],0,g.a[f].len,0,f,g.a[f].key});
                        ++h.v[site[f]].past;
                    }
                    temp[id[f]].width+=count;
                    h.emit(z,id[f],count);
                    if(used==y.width){++r;used=0;}
                }
            }
            assert(r==v.end&&used==0);
        }
        assert(h.r.size()<=g.r.size()+g.a.size()-g.v.size());
        u begin=0;
        for(auto&z:h.v){
            u n=z.past;z.in=z.past=begin;begin+=n;
        }
        assert(begin==temp.size());
        h.a.resize(begin);id.resize(begin);
        for(u i=0;i<begin;i++){
            auto e=temp[i];
            auto&z=h.v[e.to];
            e.slot=z.base;
            if(z.past!=z.in){
                auto&q=h.a[z.past-1];e.slot=q.slot+q.width;
            }
            id[i]=z.past;h.a[z.past++]=e;
        }
        for(auto&x:h.r)x.id=id[x.id];
        extra=(site.size()+id.size())*4+temp.size()*sizeof(Packet);
    }
    void locate(const Net&g,Pin&p)const{
        auto&v=g.v[p.at];
        u target=v.base+p.pos;
        auto it=upper_bound(g.a.begin()+v.in,g.a.begin()+v.past,target,[](u x,const Packet&e){return x<e.slot;});
        assert(it!=g.a.begin()+v.in);
        --it;
        assert(target<it->slot+it->width);
        p.at=site[it-g.a.begin()];p.pos=target-it->slot;
    }
    V<u> fold(const Plan&p)const{
        V<u> next(site.size(),none);
        for(u i=0;i<site.size();++i){
            u q=p.def[site[i]];if(q!=none)next[i]=h.a[q].old;
        }
        return next;
    }
    void discard(Net&result)const{
        for(auto&x:result.a)x.old=h.a[x.old].old;
    }
};
}
