#pragma once
#include "phase.hpp"
namespace residence{
struct Marked:Phase{
    Bytes keep,d,slot;
    V<u> next,spell;
    u n=0,k=0;
    wide hash=0;
    void receive(std::istream&f,std::istream&m,u policy){
        load(f);m.read((char*)&n,4);assert(m&&n==raw.size()&&policy<2);
        u bytes=(n+7)/8;Bytes marks(2*bytes);m.read((char*)marks.data(),2*bytes);assert(m);
        d.assign(n,0);keep.resize(n);next.resize(n);spell.resize(n);slot.resize(n);
        k=0;u last=n;hash=0;
        for(u j=n;j--;){
            bool v=(marks[bytes*policy+j/8]>>(j&7))&1;keep[j]=v;
            if(!v)continue;
            u x=rank[j],len=last-j;
            assert(1<=len&&len<=3&&!d[x]);
            d[x]=len;next[x]=rank[last==n?0:last];
            u w=0;for(u h=0;h<3;h++)w=(w<<8)|raw[j+h<n?j+h:(j+h)%n];
            spell[x]=w;last=j;k++;
        }
        assert(!last);
        for(u j=0;j<n;j++)if(keep[j])hash=hash*509+j+1;
        u s=0,prior=0;
        for(u x=0;x<n;x++){
            if(!(x&15))s=0;
            if(d[x]){
                assert(prior<=spell[x]);prior=spell[x];
                slot[x]=s++;
            }
        }
    }
    u id(u x)const{
        assert(x<n&&d[x]);return (x&~15u)+slot[x];
    }
};
struct LineContent{
    u k=0,dis=0,lo=0,hi=0;
    u x[16],w[16],n[16],to[16];
    void read(const Marked&p,u a){
        k=0;dis=0;
        for(u i=a;i<std::min(a+16,p.n);i++){
            if(!p.d[i])continue;
            u v=p.spell[i];
            dis+=!k||w[k-1]!=v;
            w[k]=v;x[k]=i;n[k]=p.d[i];to[k]=p.id(p.next[i]);k++;
        }
        if(k){lo=w[0];hi=w[k-1];}else lo=hi=0;
    }
};
}
