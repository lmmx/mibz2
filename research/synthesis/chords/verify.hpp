#pragma once
#include "powers.hpp"
namespace chords {
// This expansion is a test oracle. Slots are numbered vertex by
// vertex. Each starts AFTER its indicated incoming slot.
struct Table {
    vector<int> base,start,owner,to;
    int mark;
    explicit Table(const Net& g):base(g.order()),start(g.size(),-1),owner(g.n),to(g.n){
        int t=0;
        for(int i=0;i<g.order();i++){
            base[i]=t;
            g.each(i,IN,[&](int j){
                assert(g.e[j].at[IN]==i&&start[j]<0);
                start[j]=t;t+=g.e[j].w;
            });
            assert(t-base[i]==g.v[i].w&&t>base[i]);
        }
        assert(t==g.n);
        t=0;
        for(int i=0;i<g.order();i++){
            assert(base[i]==t);
            g.each(i,OUT,[&](int j){
                assert(g.e[j].at[OUT]==i&&start[j]>=0);
                for(int k=0;k<g.e[j].w;k++,t++){
                    owner[t]=j;to[t]=start[j]+k;
                }
            });
        }
        assert(t==g.n&&g.e[g.mark].w==1);
        mark=start[g.mark];
    }
    int period()const{
        int p=mark,n=0;
        do{p=to[p];++n;}while(p!=mark);
        return n;
    }
    Bytes read(const Net& g,const Words& w)const{
        Bytes b;vector<int> work;
        int x=mark;
        do{
            w.spell(g.e[owner[x]].label,b,work);
            x=to[x];
        }while(x!=mark);
        return b;
    }
};
inline bool same(const Tree& t,const Net& out){
    const auto& g=t.g;auto& w=t.w;
    Table a(g),b(out);
    vector<int> keep(g.n,-1),st;
    int k=0;
    for(int i=0;i<g.size();i++)if(t.p.state[i]==EXTERIOR){
        int j=t.index[i];
        if(j!=k++||g.e[i].w!=out.v[j].w)return false;
        for(int h=0;h<g.e[i].w;h++)keep[a.start[i]+h]=b.base[j]+h;
    }
    if(k!=out.order()||keep[a.mark]!=b.mark)return false;
    int total=0;
    Bytes before,after;
    for(int i=0;i<g.n;i++)if(keep[i]>=0){
        int j=i,u=keep[i];
        before.clear();after.clear();
        do{
            w.spell(g.e[a.owner[j]].label,before,st);
            j=a.to[j];++total;
        }while(keep[j]<0);
        int code=out.e[b.owner[u]].label;
        w.spell(code,after,st);
        if(b.to[u]!=keep[j]||before!=after||w.len(code)!=int(after.size()))return false;
    }
    return total==g.n;
}
inline std::optional<Bytes> parse(const Bytes& raw){
    Bytes out;out.reserve(raw.size());
    int k=0,c=-1;
    for(int y:raw){
        if(k==4){out.insert(out.end(),y,Byte(c));k=0;c=-1;}
        else{out.push_back(Byte(y));k=y==c?k+1:1;c=y;}
    }
    if(k==4)return {};
    return out;
}
inline Bytes final_word(const Net& g,const Words& w,int n){
    if(g.n!=1)return Table(g).read(g,w); // only for a stopped experiment
    vector<int> st;Bytes raw;raw.reserve(n);
    w.spell(g.e[g.mark].label,raw,st);return raw;
}
}
