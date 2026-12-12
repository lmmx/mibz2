#pragma once
#include "pair.hpp"
namespace waveset{
using namespace paired;
struct Walker{
    u power=1,active=0,visits=0;
    paired::Machine base; // only the L+mask selection
    V<Slot> table;
    struct Piece{
        u start=0,m=0;
        struct Term{u x,target,depth,inverse;};
        Term keys[16]{};
        u slots[16]{};
    };
    V<Piece> parts;
    V<u> id;
    u f(u x)const{
        auto&p=base.p;
        return power==1?p.to(x):p.to(p.to(x));
    }
    void initial(){
        auto&p=base.p;
        table.assign(p.L,Slot{});parts.clear();id.resize(p.n);
        visits=active=0;
        for(u i=0;i<p.L;i++){
            auto g=p.list(i);
            if(!g.k)continue;
            active++;g.order();
            for(u j=0;j<g.k;j++)id[g.a[j].id]=16*i+j;
            Code code;auto&line=table[i];
            if(code.fit(g))code.store(g,line);
            else if(Bin11::fit(g))Bin11::write(g,line);
            else{
                reorder::Hidden h;auto key=h.write(g,line);
                if(h.explicit_bits(h.prefix)<=h.bits())continue;
                wide digit[16];h.split(key,digit);
                for(u j=0;j<h.t;j++){
                    auto k=h.offset[j],m=h.offset[j+1]-k;if(m==1)continue;
                    Piece q;q.start=i*16+k;q.m=m;visits+=m;
                    u ord[16];std::iota(ord,ord+m,0u);
                    Square::permute(ord,m,digit[j]);
                    for(u a=0;a<m;a++){
                        q.keys[a].x=g.a[k+a].id;
                        q.keys[ord[a]].inverse=q.start+a;
                    }
                    parts.push_back(q);
                }
            }
        }
        for(auto&q:parts)for(u j=0;j<q.m;j++){
            auto&v=q.keys[j];auto y=f(v.x);
            while(q.start<=id[y]&&id[y]<q.start+q.m){
                y=f(y);v.depth++;assert(v.depth<q.m);
            }
            v.target=y;
        }
    }
    V<u> repeat(u variant){
        for(auto&q:parts){
            u perm[16];std::iota(perm,perm+q.m,0u);
            if(variant==1)std::reverse(perm,perm+q.m);
            if(variant==2)Square::permute(perm,q.m,scramble(q.start)%fact(q.m));
            for(u a=0;a<q.m;a++)id[q.keys[a].x]=q.start+perm[a];
        }
        V<u> changes;
        for(u t=0;t<=7-power;t++){
            if(!parts.size())break;
            for(auto&q:parts){
                // Terminal nodes can still move while the answers
                // are arriving. There is no graph and no queue.
                for(u j=0;j<q.m;j++){
                    auto&v=q.keys[j];u less=0;
                    for(u a=0;a<q.m;a++){
                        auto&w=q.keys[a];
                        less+=w.depth<v.depth||(w.depth==v.depth&&id[w.target]<id[v.target]);
                    }
                    q.slots[j]=q.keys[less].inverse;
                }
            }
            u changed=0;
            for(auto&q:parts)for(u j=0;j<q.m;j++){
                auto&z=id[q.keys[j].x];changed+=z!=q.slots[j];z=q.slots[j];
            }
            changes.push_back(changed);
            if(changed==0)break;
        }
        assert(changes.empty()||changes.back()==0);
        return changes;
    }
    void link(){
        auto&p=base.p;
        for(u x=0;x<p.n;x++)if(p.d[x]){
            auto y=id[x];auto&v=table[y>>4].a[y&15];
            assert(!(v&0x3fffffff)&&y/16==x/16);
            v|=id[f(x)];
        }
    }
};
}
