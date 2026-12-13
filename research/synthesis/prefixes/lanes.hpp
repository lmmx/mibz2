#pragma once
#include "../line_dates/model.hpp"
#include <cstring>
namespace prefix {
using namespace launch;
struct Report {
    long n=0,m=0,sets=0,regions=0,high=0,low=0,boundary=0;
    long dependent=0,outside=0,implied=0,remaining=0,wake=0,receipts=0,critical=0;
    long maxRegion=0,tail=0,worst=0,peak=0,external=0;
    std::array<long,5> at{};
    std::array<long,6> span{};
};
constexpr int delays[6]{0,64,256,1024,4096,16384};
template<int N>struct Lanes{
    using Clock=std::array<int,N>;
    struct Result{
        int w=0,d=0,s=0,n=0;
        Clock know{},wait{},owe{};
        std::array<int,6> end{};
        int start=0;
        bool post=false;
    };
    struct Name{
        int start=0,limit=0;
        Clock owe{};
    };
    Clock last{},balance{};
    vector<Result> task;
    V edge;
    Report c;
    int bias,region=0;
    char policy;
    Lanes(int size,int a,char style):edge((a+size+63)/64),bias(a),policy(style){
        task.emplace_back();
    }
    int line(int x)const{return (x+bias)/64;}
    void add(Clock&x,int q)const{
        if(q){int j=task[q].w;x[j]=max(x[j],q);}
    }
    int start()const{return int(task.size())-1;}
    Name close(int high,int begin)const{
        // All destinations in the definition have now been issued. A single
        // global start index suffices for all the componentwise comparisons.
        Name z{begin,start(),{}};
        for(int j=0;j<N;j++)z.owe[j]=last[j]>begin?last[j]:0;
        if(begin&&line(task[begin].d)==line(high-1))add(z.owe,begin);
        return z;
    }
    Clock need(const Name&z,int s)const{
        Clock x=z.owe;add(x,edge[line(s)]);return x;
    }
    int choose(const Clock&owe,int y,int q){
        if(q&&line(task[q].d)==y)return task[q].w;
        c.maxRegion=max(c.maxRegion,long(region));region=0;c.regions++;
        int w=0;
        auto cost=[&](int j){
            if(policy=='L')return balance[j];
            if(policy=='F')return task[last[j]].end[0];
            if(policy=='R')return task[last[j]].end[2];
            // With a latency price, prefer a consumer that already owns
            // the blocking instruction.
            int t=task[last[j]].end[2];
            for(int k=0;k<N;k++)if(k!=j&&owe[k])
                t=max(t,task[owe[k]].end[2]+delays[2]);
            return t;
        };
        for(int j=1;j<N;j++)if(cost(j)<cost(w))w=j;
        return w;
    }
    void issue(const Name&name,int d,int s,int n){
        assert(n>0&&d+n<=s);
        int x=line(d),y=line(d+n-1),before=start();
        Clock owe=need(name,s);
        int w=choose(owe,y,before);
        Result a;
        a.w=w;a.d=d;a.s=s;a.n=n;a.owe=owe;
        c.m++;c.n+=n;region+=n;balance[w]+=n;
        c.high+=name.start&&line(task[name.start].d)==line(s+n-1);
        c.low+=edge[line(s)]>name.limit;
        a.know=task[last[w]].know;
        int waits=0,nonlocal=0,residual=0;
        for(int j=0;j<N;j++)if(owe[j]&&j!=w){
            nonlocal++;
            int q=owe[j];
            if(a.know[j]>=q)continue;
            residual++;
            bool keep=true;
            for(int k=0;k<N;k++)if(j!=k&&task[owe[k]].know[j]>=q)keep=false;
            if(keep){a.wait[j]=q;waits++;}
        }
        c.dependent+=nonlocal>0;c.outside+=nonlocal;c.implied+=nonlocal-residual;
        c.remaining+=waits;c.wake+=waits>0;c.at[min(waits,4)]++;
        for(int j=0;j<N;j++)if(a.wait[j]){
            auto&t=task[a.wait[j]];
            if(!t.post){t.post=true;c.receipts++;}
            for(int k=0;k<N;k++)a.know[k]=max(a.know[k],t.know[k]);
        }
        for(int k=0;k<N;k++)assert(a.know[k]>=owe[k]);
        a.know[w]=before+1;
        for(int u=0;u<6;u++){
            int t=task[last[w]].end[u];
            for(int j=0;j<N;j++)if(a.wait[j])t=max(t,task[a.wait[j]].end[u]+delays[u]);
            a.end[u]=t+n;
            if(!u)a.start=t;
        }
        edge[x]=edge[y]=last[w]=before+1;
        task.push_back(a);
    }
    void finish(){
        c.maxRegion=max(c.maxRegion,long(region));
        for(int j=0;j<N;j++){
            for(int u=0;u<6;u++)c.span[u]=max(c.span[u],long(task[last[j]].end[u]));
            c.tail=max(c.tail,long(balance[j]));
        }
        assert(c.span[0]>=c.tail&&c.tail*N>=c.n);
    }
    void validate(int size)const{
        // Independent address audit. All earlier writers of a line must
        // precede this access. Later writers must be on this lane.
        V writes(edge.size()),owners(edge.size(),-1),reads(edge.size(),-1);
        V previous(N);
        V occupied(size);
        for(int i=1;i<int(task.size());i++){
            auto&a=task[i];
            int x=line(a.d),y=line(a.d+a.n-1),l=line(a.s),r=line(a.s+a.n-1);
            assert(y<=l&&a.s+a.n<=size);
            Clock need{};
            for(int j=l;j<=r;j++){
                add(need,writes[j]);
                reads[j]=reads[j]==-1||reads[j]==a.w?a.w:N;
            }
            assert(need==a.owe);
            for(int j=x;j<=y;j++){
                assert((owners[j]==-1||owners[j]==a.w)&&(reads[j]==-1||reads[j]==a.w));
                owners[j]=a.w;writes[j]=i;
            }
            for(int j=a.d;j<a.d+a.n;j++){assert(!occupied[j]);occupied[j]=i;}
            int prev=previous[a.w];
            for(int j=0;j<N;j++)if(a.wait[j]){
                int q=a.wait[j];
                assert(j!=a.w&&task[prev].know[j]<q);
                for(int k=0;k<N;k++)if(j!=k)assert(task[a.owe[k]].know[j]<q);
            }
            for(int j=0;j<N;j++)assert(a.know[j]>=task[prev].know[j]);
            previous[a.w]=i;
        }
    }
};
}
