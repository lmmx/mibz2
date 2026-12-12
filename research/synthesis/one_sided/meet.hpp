#pragma once
#include "forest.hpp"
#include <map>
namespace towers {
// A ticket has reached the start (d=0) or end (d=1) of a wire.
// Its pending range has not yet traversed that wire from either end.
struct Ticket {int d,k,x,w,r,id;};
struct Entry {Ticket t;int l,h;};
struct Meet {
    using Book=std::map<int,int>;
    vector<Book> by[2];
    vector<Entry> entry;
    vector<int> recycled,head;
    int peak=0,live=0,high=0;
    struct Stats {
        int expanded[2]{},sent=0,shrink=0,single=0,none=0,pure=0,solo=0,empty=0;
        int at_most_one=0,found=0,cross=0,scans=0,joined=0,joins=0,bigbook=0;
        int multi=0,maxslots=0,same=0,reads=0,turns=0,fast=0;
        int steps()const{return expanded[0]+expanded[1];}
    } b;
    int mass=0,cost=0,leaves=0,ready=0,span=0;
    bool good=false;
    Spine s; // just a result grammar. No call to endpoint elimination.
    vector<std::pair<int,int>> order;
    int pair(int l,int r){
        if(!l||!r)return l+r;
        int id=s.rules.size();s.rules.push_back({l,r,s.rules[l].len+s.rules[r].len});
        return id;
    }
    void settle(int x,int y,int w,int u,int v){
        int id=pair(u,v),h=s.rules[id].len;
        b.joins+=(u&&v);b.empty+=!id;
        assert(w>0);
        leaves+=w;mass+=w*h;
        order.push_back({y,int(s.nodes.size())});
        s.nodes.push_back({w,id,{-1,x},{-1,-1}});
    }
    void link(int i){
        auto& a=entry[i];
        int& h=head[a.t.w];
        a.h=h;a.l=-1;
        if(h>=0)entry[h].l=i;
        h=i;high=std::max(high,a.t.w);
    }
    void unlink(int i){
        auto a=entry[i];
        if(a.l<0)head[a.t.w]=a.h;else entry[a.l].h=a.h;
        if(a.h>=0)entry[a.h].l=a.l;
    }
    void add(Ticket t){
        auto& z=by[t.d][t.k];
        int i=entry.size();
        if(recycled.empty())entry.push_back({});
        else {i=recycled.back();recycled.pop_back();}
        auto q=z.emplace(t.x,i);assert(q.second);
        b.maxslots=std::max(b.maxslots,int(z.size()));
        b.multi+=z.size()>1;
        entry[i].t=t;link(i);++live;peak=std::max(peak,live);
    }
    void retire(int i){unlink(i);recycled.push_back(i);--live;}
    void seed(const Atlas& g,int d,const Partition& m){
        int x0=0;
        for(auto r:g.gap[d]){
            int x=r.row;
            for(int j=m.find(x);x<r.row+r.w;++j){
                auto p=m.part[j];int h=std::min(r.row+r.w,p.right);
                int k=x0+x-r.row;
                if(p.wire<0){
                    if(!d)settle(k,x+p.shift,h-x,0,0);
                }else{
                    add({d,p.wire,x-p.left,h-x,k,0});
                    ++ready;
                }
                x=h;
            }
            x0+=r.w;
        }
        assert(x0==g.ports);
    }
    // A crossing against ready opponents consumes every met lane on
    // both sides immediately. No completed interval is ever queried.
    void move(const Atlas& g,Ticket t,const Partition& m){
        auto a=g.thick[t.k];
        int d=t.d,k=d?a.f:a.l;
        auto& z=by[1-d][t.k];
        ++b.expanded[d];cost+=t.w;
        b.none+=z.empty();
        b.at_most_one+=z.size()<=1;
        int word=d?pair(a.a+1,t.id):pair(t.id,a.a+1);
        int id=-1,num=0,split=0,full=0;
        auto send=[&](int lo,int hi){
            if(lo>=hi)return;
            ++b.reads;
            int x=k+lo;
            for(int j=m.find(x);x<k+hi;++j){
                auto h=m.part[j];
                int y=std::min(k+hi,h.right);
                // Opposite roots at holes must have been met.
                assert(h.wire>=0&&x>=h.left&&h.wire!=id);
                id=h.wire;
                add({d,id,x-h.left,y-x,t.r+x-k-t.x,word});
                ++split;++b.sent;full+=y-x==t.w;x=y;
            }
        };
        auto at=z.lower_bound(t.x);
        if(at!=z.begin())--at;
        int x=t.x,end=t.x+t.w;
        while(at!=z.end()&&x<end){
            ++b.scans;
            int j=at->second;
            auto u=entry[j].t;
            if(u.x>=end)break;
            if(u.x+u.w<=x){++at;continue;}
            assert(u.w<=t.w);
            int lo=std::max(x,u.x),hi=std::min(end,u.x+u.w);
            send(x,lo);
            int v=t.r+lo-t.x,w=u.r+lo-u.x;
            if(d)settle(w,v,hi-lo,u.id,word);
            else settle(v,w,hi-lo,word,u.id);
            ++num;
            at=z.erase(at);
            assert(lo==u.x||hi==u.x+u.w);
            if(hi-lo==u.w)retire(j);
            else{
                ++b.shrink;unlink(j);
                if(lo==u.x){u.x=hi;u.r+=hi-lo;}
                u.w-=hi-lo;assert(u.w>0);
                auto o=z.emplace(u.x,j);assert(o.second);
                entry[j].t=u;link(j);
            }
            x=hi;
        }
        send(x,end);
        b.fast+=!num&&full;b.same+=full;b.joined+=num>0;b.turns+=split>1;
        b.cross+=num>1;
    }
    Meet(const Atlas& g){
        int limit=1;
        for(auto t:g.thick)limit=std::max(limit,t.w);
        head.assign(limit+1,-1);
        s.rules.resize(257,{0,0,1});s.rules[0].len=0;
        Partition m[2]={Partition(g,0),Partition(g,1)};
        for(int d:{0,1}){by[d].resize(g.thick.size());seed(g,d,m[d]);}
        while(live){
            while(high>0&&head[high]<0)--high;
            assert(high>0);
            int i=head[high];auto t=entry[i].t;
            auto count=by[t.d][t.k].erase(t.x);assert(count==1);
            retire(i);move(g,t,m[t.d]);
        }
        assert(leaves==g.ports&&cost==mass&&mass<=g.n-g.ports);
        std::sort(order.begin(),order.end());
        int y=0,prev=-1;
        for(auto [v,j]:order){
            assert(y==v);
            if(prev<0)s.head=j;else s.nodes[prev].next[0]=j;
            prev=j;y+=s.nodes[j].w;
        }
        assert(y==leaves&&s.head>=0);
        s.steps=b.steps();
        good=mass==g.n-g.ports;
    }
    void check(const Chart& oracle)const{
        assert(good==oracle.good);
        if(!good)return;
        assert(order.size()==oracle.b.size());
        int j=0;
        vector<int> st;
        for(int v=s.head;v>=0;v=s.nodes[v].next[0]){
            auto q=oracle.b[j++];
            auto a=s.nodes[v];
            assert(a.w==q.w&&a.prev[1]==q.x&&s.rules[a.id].len==q.n);
            if(a.id)st.push_back(a.id);
            int off=q.s;
            while(!st.empty()){
                int k=st.back();st.pop_back();
                if(k<=256)assert(oracle.bytes[off++]==k-1);
                else{auto h=s.rules[k];st.push_back(h.l);st.push_back(h.r);}
            }
            assert(off==q.s+q.n);
        }
    }
};
}
