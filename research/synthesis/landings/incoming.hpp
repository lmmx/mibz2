#pragma once
#include "../addresses/defer.hpp"
namespace incoming{
using namespace deferred;
// A previous action has a current mass of landing positions and one
// disposition. 0 opens fresh, >0 calls, -1 requires a mixed search.
struct Last {int mass,reply;};
struct Gate {Answer a; int first;};
struct Counts {
    long delegated=0,full=0,mix=0,ask=0,entered=0,resolved=0,fresh=0,fast=0;
    long covers=0,chunks=0,branches=0,split=0,pieces=0,repairs=0;
    long newempty=0,newfull=0,newmixed=0,raw=0,wide=0,fastwide=0,changed=0,fromend=0;
    long noowner=0,late=0,multi=0,over=0,deep=0,maxdeep=0,visible=0;
};
struct Router {
    int n;
    // Lookup on interval *starts*. An off-end sentinel closes the last landing.
    std::map<int,int> lands,sites;
    vector<Last> state;
    vector<Gate> gates;
    vector<int> chain;
    int previous=0,point=-1,step=0;
    Counts c;
    const int r;
    explicit Router(const Index&s):n(s.n),r(int(s.v.size())){
        state.push_back({0,0});gates.push_back({{},-1});chain.push_back(0);
        state.reserve(r+r/4+2);chain.reserve(r+r/4+2);gates.reserve(r+r/4+2);
        for(auto&a:s.v){
            int id=int(state.size());
            lands.emplace(a.l,id);
            state.push_back({a.w,0});
            gates.push_back({{a.f,a.f+a.w,-1,a.l-a.f,0,1,0},-1});
            chain.push_back(0);
        }
        lands.emplace(n,-1);
    }
    int probe(int x)const{
        auto it=sites.upper_bound(x);
        if(it==sites.begin())return 0;
        int id=std::prev(it)->second;
        return x<gates[id].a.hi?id:0;
    }
    int disposition(int l,int h)const{
        auto it=sites.upper_bound(l);
        if(it!=sites.begin()){
            int id=std::prev(it)->second,t=gates[id].a.hi;
            if(h<=t)return id;
            if(l<t)return -1;
        }
        return it==sites.end()||it->first>=h?0:-1;
    }
    int register_in(const Gate&g){
        int id=int(state.size());
        int l=g.a.lo+g.a.delta,h=g.a.hi+g.a.delta;
        auto it=std::prev(lands.upper_bound(l));
        int old=it->second;
        if(std::next(it)->first<h){
            std::cerr<<"violated suffix at "<<l<<' '<<h<<' '<<it->first<<' '<<std::next(it)->first<<' '<<step<<' '<<point<<'\n';
            std::abort();
        }
        assert(old>0&&l<h&&h<=n&&g.a.bytes>gates[old].a.bytes);
        int d=disposition(l,h);
        c.newempty+=d==0;c.newfull+=d>0;c.newmixed+=d<0;
        c.deep+=old>r;
        if(std::next(it)->first!=h){lands.emplace_hint(std::next(it),h,old);c.split++;}
        if(it->first==l)it->second=id;else{lands.emplace_hint(std::next(it),l,id);c.split++;}
        state[old].mass-=h-l;assert(state[old].mass>=0);
        state.push_back({h-l,d});gates.push_back(g);chain.push_back(chain[old]+1);
        c.maxdeep=max(c.maxdeep,long(chain.back()));
        if(l<=point&&point<h){
            c.repairs++;c.changed+=previous!=old;
            c.fromend+=point==g.first+g.a.delta;assert(c.fromend==c.repairs);
            previous=id;
        }
        c.over+=l<g.a.hi&&g.a.lo<h;
        return id;
    }
    void mark(int id){
        auto a=gates[id].a;
        int l=a.lo,h=a.hi;
        auto it=sites.lower_bound(l);
        assert(it==sites.end()||it->first>=h);
        assert(it==sites.begin()||gates[std::prev(it)->second].a.hi<=l);
        sites.emplace_hint(it,l,id);c.covers+=h-l;
        // Update every previous source landed on by this interval.
        auto q=std::prev(lands.upper_bound(l));int count=0;
        while(q->first<h){
            int b=q->second;auto&z=state[b];
            int w=min(h,std::next(q)->first)-max(l,q->first);
            assert(w>0&&w<=z.mass&&z.reply<=0);
            if(!z.reply){
                if(w==z.mass){z.reply=id;c.full++;}
                else{z.reply=-1;c.mix++;}
                c.delegated+=b>r;
            }else c.branches++;
            ++q;++count;
        }
        c.multi+=count>1;c.chunks+=count;
    }
    void install(const Gate&g){int id=register_in(g);mark(id);}
    void arrive(int last,int x){
        point=x;previous=last;step++;
        if(last>0&&std::prev(lands.upper_bound(x))->second!=last)c.noowner++;
        assert(!c.noowner&&!c.changed);
    }
    int act(int x,bool nonsingle){
        if(!previous)return 0;
        int id=std::prev(lands.upper_bound(x))->second;
        bool other=id!=previous;
        c.late+=other;
        if(other){
            std::cerr<<"lost owner at "<<x<<", old "<<previous<<" now "<<id<<" step "<<step<<" r "<<r<<"\n";std::abort();
        }
        c.raw+=previous<=r;
        int v=state[previous].reply;
        int truth=probe(x);
        assert(v<0||v==truth);
        c.ask++;c.entered+=truth>0;
        c.resolved+=v>=0;c.fresh+=v==0;c.fast+=v>0;
        c.wide+=nonsingle;c.fastwide+=nonsingle&&v>=0;
        return v>=0?v:probe(x);
    }
    void finish(){
        c.pieces=lands.size()-1;
        for(auto&t:state)c.visible+=t.mass>0;
        assert(c.chunks<=c.pieces+long(sites.size()));
    }
};
}
