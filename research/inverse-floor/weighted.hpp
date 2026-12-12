#pragma once
#include "payload.hpp"
#include "endtags.hpp"
#include <string>
namespace weighted{
using namespace payload;
using burst::Input;
// Block-local grants for this investigation: L runs and primary.
// No dense symbol column, full Psi or inverse order array used here.
struct Segments{
    struct Run{u x,y; b a;};
    V<Run> runs;
    V<u> inF;
    std::array<u,256> c,h;
    void build(const Input&s){
        h.fill(0);c.fill(0);
        runs.clear();std::array<u,256> at{};
        for(u v:s.r){at[b(v)]++;h[b(v)]+=v>>8;}
        std::exclusive_scan(h.begin(),h.end(),c.begin(),0u);
        std::exclusive_scan(at.begin(),at.end(),at.begin(),0u);
        inF.resize(s.r.size());auto next=c;u x=0;
        for(u v:s.r){
            b a=b(v);inF[at[a]++]=runs.size();
            runs.push_back({x,next[a],a});x+=v>>8;next[a]+=v>>8;
        }
        assert(x==s.n);
    }
    u find(u x)const{
        return std::upper_bound(runs.begin(),runs.end(),x,
            [](u x,const Run&r){return x<r.x;})-runs.begin()-1;
    }
    b f(u y)const{return b(std::upper_bound(c.begin(),c.end(),y)-c.begin()-1);}
    u lf(u x)const{auto&r=runs[find(x)];return r.y+x-r.x;}
    u psi(u y)const{
        auto it=std::upper_bound(inF.begin(),inF.end(),y,[&](u y,u i){return y<runs[i].y;});
        auto&r=runs[*--it];return r.x+y-r.y;
    }
};
struct Weigh{
    struct Node{
        u y,next=inf,gap=0;
        b label=0,count=1;
        bool root=true,accept=false,skip=false;
    };
    V<Node> nodes;
    burst::Halos halo;
    bool valid=true;
    u consult=0,arcs=0,starts=0,active=0,ignored=0,chains=0,maxchain=0;
    u alarm=inf;
    u exact=0,allow=0;
    u locate(u y)const{
        auto it=std::lower_bound(nodes.begin(),nodes.end(),y,
            [](const Node&n,u x){return n.y<x;});
        if(it==nodes.end()||it->y!=y)return inf;
        return it-nodes.begin();
    }
    bool certify(const Input&s,const Segments&g){
        valid=true;alarm=inf;
        consult=arcs=starts=active=ignored=chains=maxchain=0;
        halo.build(s,false);nodes.clear();
        for(u y:halo.cut[3]){
            nodes.push_back({y});auto&v=nodes.back();
            v.label=g.runs[g.find(y)].a;v.count=g.f(y);
            v.skip=s.n<5;
            u x=y;
            for(u j=0;!v.skip&&j<4;++j){
                v.skip=x==s.p;
                if(!v.skip&&j<3){x=g.lf(x);consult++;}
            }
            ignored+=v.skip;
            if(y==s.p&&s.n>=4)alarm=nodes.size()-1;
        }
        // p is skipped as raw site zero. Its same node can serve as
        // the virtual terminal without adding an extra vertex.
        for(u i=0;i<nodes.size();i++){
            Node&v=nodes[i];if(v.skip&&i!=alarm)continue;
            u y=v.y;
            for(u j=1;j<=4;j++){
                y=g.lf(y);consult++;
                if(y==s.p)break;
                u k=locate(y);
                if(k!=inf&&!nodes[k].skip){
                    auto&prior=nodes[k];assert(prior.next==inf);
                    prior.next=i;v.gap=j;v.root=false;arcs++;break;
                }
            }
        }
        exact=allow=s.n;
        for(u i=0;i<nodes.size();i++)if(nodes[i].root&&(!nodes[i].skip||i==alarm)){
            u run=0,dist=5;chains++;
            for(u k=i;k!=inf;k=nodes[k].next){
                Node&v=nodes[k];run++;starts++;assert(run<=nodes.size());
                dist+=v.gap;
                if(dist>=5){
                    if(k==alarm)valid=false;
                    else{
                        exact=exact-1+v.count;allow+=v.count?u(v.count-1):0;
                        active++;v.accept=true;
                    }
                    dist=0;
                }
            }
            maxchain=std::max(run,maxchain);
        }
        return starts+ignored==nodes.size()+(alarm!=inf)&&starts==arcs+chains;
    }
    void build(const Input&s,const Segments&g){
        assert(certify(s,g));
    }
};
struct Shifter{
    std::array<std::array<u,32>,32> powers;
    static u apply(const std::array<u,32>&m,u x){
        u y=0;
        while(x){y^=m[std::countr_zero(x)];x&=x-1;}
        return y;
    }
    Shifter(){
        for(u j=0;j<32;j++)powers[0][j]=feed(1u<<j,0);
        for(u k=1;k<32;k++)for(u j=0;j<32;j++)
            powers[k][j]=apply(powers[k-1],powers[k-1][j]);
    }
    u shift(u x,u n)const{
        while(n){x=apply(powers[std::countr_zero(n)],x);n&=n-1;}
        return x;
    }
};
inline const Shifter advance{};
struct Summary{
    u raw=0,count=0,crc=0;
    int peak=0;
    int delta()const{return int(count)-int(raw);}
    void emit(Bytes&dst,b a,u times){
        raw++;count+=times;peak=std::max(peak,delta());
        while(times--){crc=feed(crc,a);dst.push_back(a);}
    }
    void append(const Summary&s){
        peak=std::max(peak,delta()+s.peak);
        crc=advance.shift(crc,s.count)^s.crc;count+=s.count;raw+=s.raw;
    }
    u final_crc()const{return ~(crc^advance.shift(~0u,count));}
};
}
