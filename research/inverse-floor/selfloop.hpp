#pragma once
#include "sparse.hpp"
namespace chains {
struct Way{u at,width,to;};
struct Observation{
    V<Way> self,loop;
    V<Pin> centers;
    V<Start> cites;
    u seen=0,hits=0,n=0,families=0,look=0,steps=0,merges=0;
    u current=none,count=0;
    static void emit(V<Way>&v,u at,u width,u to){
        if(!v.empty()&&v.back().at+v.back().width==at&&v.back().to+v.back().width==to)
            v.back().width+=width;
        else v.push_back({at,width,to});
    }
    void operator()(const Packet&old,const Packet&f,u x,u width){
        ++seen;
        if(old.from!=old.to)return;
        ++hits;n+=width;
        emit(self,x,width,x);
        if(f.from!=f.to)return;
        if(current!=f.from){
            current=f.from;count=0;
        }
        assert(f.len==1&&count+width<=f.width);
        emit(loop,x,width,f.slot+count);
        count+=width;
    }
    V<Way> filter(const V<Way>&target){
        V<Way> ans;
        u j=0;
        for(auto e:loop){
            u y=e.to,end=y+e.width;
            while(j<target.size()&&target[j].at+target[j].width<=y){++j;++merges;}
            for(u k=j;k<target.size()&&target[k].at<end;++k){
                auto a=target[k];++merges;
                u l=max(y,a.at),r=min(end,a.at+a.width);assert(l<r);
                emit(ans,e.at+l-y,r-l,l);
            }
        }
        return ans;
    }
    void finish(const Net&base,const Plan&p){
        auto&h=p.h;auto&g=p.g;
        auto pairs=filter(self);
        auto trip=filter(pairs);
        u vtx=0,i=h.v.front().in;
        for(auto w:trip){
            u x=w.at,end=x+w.width;
            while(x<end){
                while(h.v[vtx].base+h.v[vtx].width<=x){++vtx;i=h.v[vtx].in;++look;}
                while(i<h.v[vtx].past&&h.a[i].slot+h.a[i].width<=x){++i;++look;}
                assert(i<h.v[vtx].past);
                auto&arrival=h.a[i];assert(arrival.slot<=x);
                auto stop=arrival.to;
                auto&v=h.v[stop];
                auto z=g.a[arrival.old];
                // Last lifted vertex before this arrival. It supplies
                // the F byte following aaaa, even on a contracted path.
                for(u j=1;j<arrival.len;++j){assert(p.def[z.to]!=none);z=g.a[p.def[z.to]];++steps;}
                assert(p.map[z.to]==stop);
                auto a=byte_t(base.a[z.to].key),b=byte_t(base.a[z.from].key);
                ++families;
                u lim=min(end,arrival.slot+arrival.width);
                for(;x<lim;++x){
                    u y=w.to+x-w.at;assert(v.base<=y&&y<v.base+v.width);
                    centers.push_back({stop,y-v.base,0});
                    cites.push_back({y,a,b});
                }
            }
        }
    }
};
inline V<Start> orient(u n,const Net&g,Pin primary,const V<Pin>&pins,const V<Start>&value){
    auto out=value;
    Link link(g);
    V<u> at(g.mass);
    u root=g.v[primary.at].base+primary.pos,x=root,d=n-primary.shift;
    for(u i=0;i<g.mass;++i){
        auto e=link.slots[x];
        auto len=g.a[e.label].len;
        d=d>=len?d-len:n+d-len;
        x=e.next;at[x]=d;
        assert(x!=root||i+1==g.mass);
    }
    assert(x==root&&d==(n-primary.shift)%n);
    for(u i=0;i<pins.size();++i){
        auto z=pins[i];
        out[i].pos=(at[g.v[z.at].base+z.pos]+z.shift+2*n-2)%n;
    }
    sort(out.begin(),out.end());
    return out;
}
}
