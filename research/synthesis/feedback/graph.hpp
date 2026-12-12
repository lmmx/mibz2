#pragma once
#include "../chains/paths.hpp"
#include <queue>
#include <algorithm>
namespace feedback{
using std::vector;
using std::min;
using std::max;
using VI=vector<int>;
using GraphInput=paths::Order;
struct Port{int tail,head,len;};
struct Ends{
    int first=-1,past=-1;
    void include(int j){
        if(first<0)first=j;
        else assert(past==j);
        past=j+1;
    }
    int degree()const{return past-first;}
};
struct Vertex{ Ends in,out;int w; };
struct Graph{
    vector<Port> arcs;
    vector<Vertex> mark;
    int n=0,r=0,big=0;
    explicit Graph(const GraphInput&a):mark(a.e.size()),n(a.n),r(int(a.e.size())){
        arcs.reserve(2*r);
        for(int i=0;i<r;i++){
            mark[i].w=a.e[i].w;
            if(mark[i].w>mark[big].w)big=i;
        }
        int s=0,t=0,lo=0;
        while(lo<n){
            int i=a.F[s],j=a.L[t];
            auto &x=a.e[i],&y=a.e[j];
            int a1=x.f+x.w,b1=y.l+y.w,end=min(a1,b1);
            assert(end>lo);
            mark[i].out.include(arcs.size());mark[j].in.include(arcs.size());
            arcs.push_back({i,j,end-lo});
            lo=end;s+=end==a1;t+=end==b1;
        }
        assert(s==r&&t==r&&int(arcs.size())<2*r);
    }
    template<class Function>void each(Ends a,Function f)const{
        for(int k=a.first;k<a.past;k++)f(arcs[k],k);
    }
    VI raw()const{VI a(r);std::iota(a.begin(),a.end(),0);return a;}
    VI sizes()const{
        auto v=raw();
        std::stable_sort(v.begin(),v.end(),[&](int i,int j){return mark[i].w>mark[j].w;});
        return v;
    }
    VI dfs(bool reverse=false)const{
        VI stack,step(r,-1),answer;
        auto work=[&](int i){
            if(step[i]>=0)return;
            stack.push_back(i);
            while(!stack.empty()){
                int v=stack.back();
                auto a=reverse?mark[v].in:mark[v].out;
                if(step[v]<0)step[v]=a.first;
                if(step[v]==a.past){stack.pop_back();answer.push_back(v);continue;}
                auto z=arcs[step[v]++];
                int x=reverse?z.tail:z.head;
                if(step[x]<0)stack.push_back(x);
            }
        };
        work(big);
        for(int i=0;i<r;i++)work(i);
        if(!reverse)std::reverse(answer.begin(),answer.end());
        return answer;
    }
};
inline VI ranks(const VI&order){
    VI p(order.size(),-1);
    int k=0;
    for(int i:order){assert(p[i]<0);p[i]=k++;}
    return p;
}
struct Bill{
    int mass=0,port=0,cut=0,maximum=0,shorts=0,large=0;
    int idle=0,ready=0,alone=0,full=0,cross=0;
    int64_t sum=0,mass2=0;
    explicit Bill(const Graph&g,const VI&order){
        assert(int(order.size())==g.r);
        auto p=ranks(order);
        VI edges(g.r),extra(g.r);
        for(auto a:g.arcs){
            int d=p[a.head]-p[a.tail];assert(a.len>0);
            if(d<=0){d+=g.r;mass+=a.len;port++;extra[a.head]+=a.len;}
            sum+=int64_t(d)*a.len;
            mass2+=d;
        }
        assert(sum==int64_t(mass)*g.r);
        int live=mass,stored=port;
        for(auto v:order){
            auto&h=g.mark[v];assert(h.w<=live);
            live-=h.w;stored-=h.in.degree();
            assert(stored>=0);
            live+=h.w;stored+=h.out.degree();
            if(!extra[v])ready++;
            else{
                cut++;alone+=extra[v]==1;
                full+=extra[v]==h.w;
                maximum=max(maximum,extra[v]);
                shorts+=min(extra[v],16);
                large+=extra[v]>=16;
            }
            cross=max(cross,stored);
        }
        assert(live==mass&&stored==port);
    }
};
} // namespace feedback
