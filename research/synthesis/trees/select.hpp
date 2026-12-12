#pragma once
#include "../chains/paths.hpp"
namespace trees {
using namespace diag;
using paths::Order;
using paths::Edge;
struct Event {
    int at[2],w,score,slot[2]={-1,-1};
    bool internal=false;
    int peer(int i)const{return at[0]^at[1]^i;}
};
struct Bill {
    int price=0,edges=0,loops=0,eligible=0,chosen=0,dropped=0,cycles=0;
    int roots=0,peak=0,height=0,equal=0,one=0,both=0;
    int junction=0,visits=0,inspected=0,carried=0,joined=0,groups[2]={};
    int aliases=0,cap=0,ties=0,parts=0,maxlen=0,vol=0,area=0;
    int depth=0,items=0,aback=0,bback=0,transfers=0;
    long long score=0,possible=0;
};
struct Union {
    vector<int> d;
    int visits=0;
    explicit Union(int n):d(n,-1){}
    int root(int i){
        while(d[i]>=0){
            ++visits;
            int v=d[i];
            if(d[v]>=0)d[i]=d[v];
            i=v;
        }
        return i;
    }
    bool use(int i,int j){
        i=root(i);j=root(j);if(i==j)return false;
        if(d[i]>d[j])std::swap(i,j);
        d[i]+=d[j];d[j]=i;return true;
    }
};
struct Range {
    int first[2]={-1,-1},last[2]={-1,-1};
    int degree=0,sum=0;
};
struct Graph {
    Bill b;
    vector<Event> edges;
    vector<Range> strip;
    vector<int> sorted;
    int r,remaining=0,mark=-1;
    // Side 0 at a vertex receives a predecessor via its F interval,
    // side 1 sends into a successor from the L interval.
    Graph(const Order& o,int cost):r(o.e.size()){
        b.price=cost;strip.resize(r);
        int i=0,j=0,x=0;
        while(x<o.n){
            int u=o.F[i],v=o.L[j];auto f=o.e[u],l=o.e[v];
            int h=f.f+f.w,t=l.l+l.w;
            int y=std::min(h,t),w=y-x;assert(w>0);
            int delta=1-int(f.f==l.l)-int(h==t);
            int z=cost<0?1:w-cost*delta;
            if(u==v){++b.loops;z=0;}
            if(x<=o.p&&o.p<y){assert(x==o.p&&w==1);z=0;}
            int id=edges.size();
            if(z>0)sorted.push_back(id);
            Event a{{u,v},w,z};
            edges.push_back(a);
            for(int s:{0,1}){
                auto& q=strip[a.at[s]];
                if(q.first[s]<0)q.first[s]=id;
                q.last[s]=id;
            }
            x=y;i+=x==h;j+=x==t;
        }
        assert(i==r&&j==r);
        b.edges=edges.size();b.eligible=sorted.size();
    }
    void radix(){
        // Descending scores. Two stable 10-bit digits, bounded
        // by the maximum block length plus the chosen price.
        vector<int> tmp(sorted.size());
        for(int sh=0;sh<20;sh+=10){
            int bucket[1024]{};
            auto digit=[&](int e){return 1023-((edges[e].score>>sh)&1023);};
            for(int e:sorted){assert(edges[e].score<(1<<20));++bucket[digit(e)];}
            int z=0;
            for(int& c:bucket){int n=c;c=z;z+=n;}
            for(int e:sorted)tmp[bucket[digit(e)]++]=e;
            sorted.swap(tmp);
        }
    }
    void select(const Order& o){
        if(b.price>=0)radix();
        Union d(r);
        for(int e:sorted){
            auto& a=edges[e];int i=a.at[0],j=a.at[1];
            if(!d.use(i,j)){++b.cycles;b.dropped+=a.w;continue;}
            ++b.chosen;b.score+=a.score;
            int z=paths::Pick::delta(o.e[j],o.e[i]);
            b.equal+=z==-1;b.one+=z==0;b.both+=z==1;
            a.internal=true;
            for(int v:a.at){
                auto& s=strip[v];++s.degree;s.sum^=e;
                b.peak=std::max(b.peak,s.degree);
            }
        }
        b.visits=d.visits;
        b.roots=r-b.chosen;
        for(int j=1;j<int(edges.size());j++)if(edges[j].internal&&edges[j-1].internal)
            for(int s:{0,1})b.junction+=edges[j].at[s]==edges[j-1].at[s];
    }
    long long best(int j,Union d)const{
        if(j==int(sorted.size()))return 0;
        auto e=edges[sorted[j]];
        long long z=best(j+1,d);
        if(d.use(e.at[0],e.at[1]))z=std::max(z,static_cast<long long>(e.score)+best(j+1,d));
        return z;
    }
};
}
