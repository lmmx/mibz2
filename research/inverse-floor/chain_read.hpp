#pragma once
#include "recurrence.hpp"
#include "inspect.hpp"
namespace chains {
using Bytes=V<byte_t>;
struct Text{
    V<u> at;
    Bytes lf;
    Text()=default;
    Text(const Builder&b,const Net&g){
        for(auto&e:g.a){
            at.push_back(lf.size());
            b.emit_lf(e.old,lf);
            assert(lf.size()==at.back()+e.len);
        }
        at.push_back(lf.size());
    }
    // Reference recipe expansion. Only length and the previous column
    // are needed in addition to one previous packet ID per new packet.
    Text(const Text&prev,const Plan&p){
        for(auto&e:p.h.a){
            at.push_back(lf.size());
            u remaining=e.len,id=e.old;
            while(remaining){
                auto&x=p.g.a[id];assert(x.len<=remaining);
                lf.insert(lf.end(),prev.lf.begin()+prev.at[id],prev.lf.begin()+prev.at[id+1]);
                remaining-=x.len;
                id=p.def[x.to];assert(!remaining||id!=none);
            }
        }
        at.push_back(lf.size());
    }
};
struct Link{
    V<Cell> slots;
    explicit Link(const Net&g):slots(g.mass){
        V<u> cur;
        for(auto&e:g.a)cur.push_back(e.slot);
        for(u j=0;j<g.v.size();++j){
            auto&v=g.v[j];u q=v.base;
            assert(v.width&&v.out<v.end&&v.in<v.past);
            for(u h=v.in;h<v.past;h++){
                auto&e=g.a[h];assert(e.to==j&&e.slot==q);q+=e.width;
            }
            assert(q==v.base+v.width);q=v.base;
            for(u h=v.out;h<v.end;h++){
                auto e=g.r[h];assert(e.width&&g.a[e.id].from==j);
                for(u i=0;i<e.width;i++)slots[q++]={cur[e.id]++,e.id};
            }
            assert(q==v.base+v.width);
        }
        for(u i=0;i<cur.size();++i)assert(cur[i]==g.a[i].slot+g.a[i].width);
    }
    Bytes answer(const Net&g,const Text&t,Pin p,u n)const{
        assert(p.at!=none);
        u base=g.v[p.at].base+p.pos,x=base;
        Bytes tmp;tmp.reserve(n);
        do{
            auto c=slots[x];x=c.next;
            tmp.insert(tmp.end(),t.lf.begin()+t.at[c.label],t.lf.begin()+t.at[c.label+1]);
            assert(tmp.size()<=n);
        }while(x!=base);
        u pos=(tmp.size()-p.shift%tmp.size())%tmp.size();
        Bytes out(n);
        for(auto it=out.rbegin();it!=out.rend();it++){
            *it=tmp[pos];if(++pos==tmp.size())pos=0;
        }
        return out;
    }
    void check(const Plan&p,const Link&next,Pin mark)const{
        auto&g=p.g;auto&h=p.h;
        V<u> reduced(g.mass,none);
        u n=0;
        for(u i=0;i<g.mass;i++){
            u id=slots[i].label;
            if(p.def[g.a[id].from]!=id)reduced[i]=n++;
        }
        assert(n==h.mass);
        V<bool> used(g.mass);
        for(u i=0;i<g.mass;i++)if(reduced[i]!=none){
            u j=i,cost=0;
            do{
                assert(!used[j]);used[j]=true;
                auto x=slots[j];cost+=g.a[x.label].len;j=x.next;
            }while(reduced[j]==none);
            auto y=next.slots[reduced[i]];
            auto&e=h.a[y.label];
            assert(y.next==reduced[j]&&e.old==slots[i].label&&e.len==cost);
        }
        assert(find(used.begin(),used.end(),false)==used.end());
        if(mark.at!=none){
            u i=g.v[mark.at].base+mark.pos;
            while(reduced[i]==none){auto x=slots[i];i=x.next;mark.shift+=g.a[x.label].len;}
            assert(reduced[i]==h.v[p.pin.at].base+p.pin.pos&&mark.shift==p.pin.shift);
        }
    }
};
inline Pin pin(const Builder&b,u mark){
    Position p{mark,0};
    for(u k=0;k<b.k;k++)p=b.move_mark(k,p);
    for(u i=0;i<b.g.node.size();++i){
        auto&v=b.g.node[i];
        if(v.lo<=p.row&&p.row<v.hi)return {i,p.row-v.lo,p.shift};
    }
    return {};
}
}
