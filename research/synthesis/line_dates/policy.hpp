#pragma once
#include "model.hpp"
#include <bit>
#include <map>
#include <set>
#include <string>
namespace launch{
struct Ends{
    int x,y,l,r;
    Ends(const Copy&c,int b):x((c.d+b)/64),y((c.d+c.n-1+b)/64),l((c.s+b)/64),r((c.s+c.n-1+b)/64){
        assert(x<=y&&y<=l&&l<=r);
    }
    template<class F> void write(F fn)const{fn(x);if(x!=y)fn(y);}
    template<class F> void read(F fn)const{if(l>y)fn(l);if(r>l)fn(r);}
};
struct Clock{
    // At most fourteen external writing commands at a donor's endpoints
    // when every destination has at least nine bytes. With dependencies at most sixteen. Keep residues mod 32.
    using Mask=uint32_t;
    static int next(int ready,Mask exclude){
        auto x=std::rotr<Mask>(exclude,ready);
        assert(std::popcount(x)<=16);
        return ready+std::countr_one(x);
    }
    static Mask flag(int t){return Mask(1u<<(t&31));}
    V time;
    int top=0,moved=0,blocks=0,forbidden=0,two=0,names=0,near=0,maxskip=0;
    // D is the original. O dynamic online, H immutable, L clipped by latest,
    // E earliest deadlines first with additional reader incidence.
    void run(const Jobs&a,int bias,char mode){
        int size=a.q.size(),lines=(a.size+bias+63)/64;
        time.resize(size);
        V order(size),writer(lines),limit(size,1000000);
        vector<Mask> used(lines),read(lines);
        std::iota(order.begin(),order.end(),0);
        if(mode=='E'||mode=='L')limit=a.latest(11);
        if(mode=='E'){
            std::stable_sort(order.begin(),order.end(),[&](int x,int y){return limit[x]<limit[y];});
        }
        std::map<std::pair<int,int>,std::array<int,2>> birth;
        std::map<std::array<int,3>,int> remain;
        if(mode=='K')for(auto c:a.q)remain[{c.s,c.n,c.w}]+=c.caller;
        for(int i:order){
            auto c=a.q[i];Ends e(c,bias);
            int t=1;
            for(int j=c.l;j<c.r;j++){
                assert(time[j]>0);
                t=max(t,time[j]+1);
            }
            int begin=t;
            Mask exclude=0;
            e.read([&](int l){
                if(mode=='H')t=max(t,1+writer[l]);
                exclude|=used[l];
            });
            if(mode=='E')e.write([&](int l){exclude|=read[l];});
            if(mode!='D'&&mode!='H'){
                int h=next(t,exclude);
                if(mode=='W'||mode=='P')limit[i]=max(t,13-c.w);
                if(mode=='C'||mode=='S'||mode=='T'||mode=='R'){
                    limit[i]=max(t,12-c.caller);
                    if(mode=='T')h=limit[i];
                    if(mode=='R')h=max(t,1+((a.size-c.s-c.n)/64)%max(1,12-c.caller));
                }
                if(mode=='K'||mode=='A'||mode=='B'||mode=='F'){
                    int range=c.caller==1?11:(mode=='A'?std::max(1,13-c.w):1);
                    if(mode=='F'&&c.caller==1)range=8;
                    if(mode=='K'){
                        int debt=remain[{c.s,c.n,c.w}];
                        assert(1<=debt&&debt<c.w);
                        range=max(1,12-debt);
                    }
                    h=max(t,1+((a.size-c.s-c.n)/64)%range);
                }
                if(h>limit[i]){blocks++;h=(mode=='P'||mode=='S')?limit[i]:t;}
                t=h;
            }
            assert(t<=limit[i]);
            if(mode!='H')forbidden+=bool(exclude&flag(t));
            e.write([&](int l){
                writer[l]=max(writer[l],t);
                used[l]|=flag(t);
            });
            if(mode=='E')e.read([&](int l){read[l]|=flag(t);});
            assert(c.n>=9);
            near+=e.l==e.y;
            if(mode=='O'||mode=='H'||mode=='D'){
                auto&z=birth[{c.s,c.n}][e.l==e.y];
                if(z)assert(z==t);else z=t;
            }
            maxskip=max(maxskip,t-begin);
            time[i]=t;top=max(top,t);moved+=t!=c.t;
        }
        names=birth.size();
        for(auto&z:birth){auto t=z.second;two+=t[0]&&t[1]&&t[0]!=t[1];}
    }
};
struct Groups{
    V parent;
    explicit Groups(int n):parent(n,-1){}
    int get(int a){return parent[a]<0?a:parent[a]=get(parent[a]);}
    void join(int x,int y){
        x=get(x);y=get(y);
        if(x==y)return;
        if(parent[x]>parent[y])std::swap(x,y);
        parent[x]+=parent[y];parent[y]=x;
    }
};
struct Check{
    int levels=0,hits=0,joins=0,wlo=0,whi=0,wpeak=0,lo=0,hi=0,peak=0,tardy=0;
    static void charge(const V&v,const Jobs&a,Groups&g,int&lo,int&hi,int&peak){
        V b(v.size());
        for(int i=0;i<int(v.size());i++)b[g.get(i)]+=a.q[v[i]].n;
        std::sort(b.rbegin(),b.rend());assert(!b.empty());
        int sum=std::accumulate(b.begin(),b.end(),0);
        std::array<int,8> load{};
        for(int w:b)if(w)*std::min_element(load.begin(),load.end())+=w;
        lo+=max(b[0],(sum+7)/8);hi+=*std::max_element(load.begin(),load.end());peak=max(peak,b[0]);
    }
    void score(const Jobs&a,int bias,const Clock&c){
        int count=(a.size+bias+63)/64;
        vector<V> by(c.top+1);
        V writer(count,-1),last(count);
        for(int i=0;i<int(a.q.size());i++){
            auto q=a.q[i];int h=c.time[i];
            by[h].push_back(i);
            for(int j=q.l;j<q.r;j++)assert(c.time[j]<h);
            Ends(q,bias).write([&](int l){last[l]=max(last[l],h);});
        }
        for(int h=1;h<=c.top;h++){
            auto&v=by[h];if(v.empty())continue;
            levels++;Groups g(v.size());V touched;
            for(int j=0;j<int(v.size());j++){
                auto q=a.q[v[j]];
                Ends(q,bias).write([&](int l){
                    if(writer[l]<0){writer[l]=j;touched.push_back(l);}
                    else g.join(j,writer[l]);
                });
            }
            charge(v,a,g,wlo,whi,wpeak);
            vector<std::pair<int,int>> arcs;
            for(int j=0;j<int(v.size());j++){
                auto q=a.q[v[j]];Ends e(q,bias);
                bool conflict=false,after=false;
                for(int l=e.l;l<=e.r;l++){
                    after|=l>e.y&&last[l]>=h;
                    if(writer[l]<0||g.get(writer[l])==g.get(j))continue;
                    conflict=true;arcs.emplace_back(writer[l],j);
                }
                hits+=conflict;tardy+=after;
            }
            for(auto[x,y]:arcs)if(g.get(x)!=g.get(y)){g.join(x,y);joins++;}
            charge(v,a,g,lo,hi,peak);
            for(int l:touched)writer[l]=-1;
        }
    }
};
}
