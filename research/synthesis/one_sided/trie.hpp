#pragma once
#include "forest.hpp"
#include <unordered_map>
#include <queue>
#include <string>
namespace words {
using namespace towers;
struct Node {
    int parent,letter,mass=0,cells=0;
    bool pay=false,wide=false;
};
struct Trie {
    vector<Node> z{{-1,-1}};
    std::unordered_map<uint64_t,int> loc;
    int step(int u,int a){
        auto r=loc.emplace((uint64_t(u)<<32)+a,z.size());
        if(r.second)z.push_back({u,a});
        return r.first->second;
    }
    int size()const{return int(z.size())-1;}
    void check()const{
        for(auto [p,x,m,c,paid,wide]:z){
            (void)x;
            if(p<0)continue;
            assert(m>0);
            assert(!p||((!paid||z[p].pay)&&(!wide||z[p].wide)));
        }
    }
};
struct Term {int first,w;vector<int> p,q;};
struct Choice {
    int n=0,m=0,matched=0,volume=0,calls=0,full=0,wide=0,cells=0,lift=0,unary=0,middle=0,joins=0,types=0;
    long long doubles=0;
    int ps=0,qs=0;
};
struct Solve {
    Trie x,y;
    vector<Term> words;
    std::unordered_map<int,int> id;
    // Insert a word given in reverse spelling. No geometry needed here.
    void insert(const vector<int>& rev,int weight) {
        int t=0;
        for(auto h=rev.rbegin();h!=rev.rend();++h){
            t=x.step(t,*h);x.z[t].mass+=weight;
        }
        auto k=id.emplace(t,words.size());
        int h=rev.size();
        if(k.second){
            Term w{t,0,vector<int>(h),vector<int>(h)};
            for(int i=0,u=t;i<h;i++){w.p[i]=u;u=x.z[u].parent;}
            words.push_back(std::move(w));
        }
        auto& b=words[k.first->second];
        b.w+=weight;
        for(int i=0,u=0;i<h;i++){
            u=y.step(u,rev[i]);y.z[u].mass+=weight;
            b.q[i]=u;
        }
    }
    void lifts(const Atlas&g,const Tree&t,bool s){
        auto& p=s?y:x;
        vector<int> nod(t.c.size());
        for(int i=t.roots;i<int(t.c.size());i++){
            auto h=t.c[i];
            nod[i]=p.step(nod[h.p],g.thick[h.wire].a);
            ++p.z[nod[i]].cells;
        }
    }
    Choice solve(){
        int n=x.size(),m=y.size();
        Choice b;b.n=n;b.m=m;
        b.types=id.size()-id.count(0);
        vector<vector<int>> adj(n+1);
        for(auto& a:words) {
            int h=a.p.size();b.volume+=h;
            for(int i=0;i<h;i++){
                int r=a.p[i],s=a.q[i];adj[r].push_back(s);
                assert(x.z[r].letter==y.z[s].letter);
                if(x.z[r].mass>=y.z[s].mass)x.z[r].wide=true;
                else y.z[s].wide=true;
            }
        }
        // Global bipartite matching separates into the per-letter graphs.
        vector<int> L(n+1),R(m+1),d(n+1),next(n+1);
        auto bfs=[&](){
            std::fill(d.begin(),d.end(),-1);
            std::queue<int> q;
            for(int i=1;i<=n;i++)if(!L[i]){q.push(i);d[i]=0;}
            while(!q.empty()){
                int i=q.front();q.pop();
                if((d[0]>=0&&d[i]>=d[0])||!i)continue;
                for(int s:adj[i])if(d[R[s]]<0){
                    d[R[s]]=d[i]+1;q.push(R[s]);
                }
            }
            return d[0]>=0;
        };
        auto dfs=[&](auto& me,int r)->bool{
            if(!r)return true;
            for(int& j=next[r];j<int(adj[r].size());++j){
                int s=adj[r][j],v=R[s];
                if(d[v]==d[r]+1&&me(me,v)){
                    L[r]=s;R[s]=r;return true;
                }
            }
            d[r]=-1;return false;
        };
        while(bfs()){
            std::fill(next.begin(),next.end(),0);
            for(int i=1;i<=n;i++)if(!L[i]&&dfs(dfs,i))++b.matched;
        }
        for(int i=1;i<=n;i++)x.z[i].pay=d[i]<0;
        for(int j=1;j<=m;j++){
            auto k=R[j];
            y.z[j].pay=k&&d[k]>=0;
            if(k)assert((x.z[k].pay!=y.z[j].pay)&&L[k]==j);
        }
        x.check();y.check();
        for(auto& a:words) {
            int xp=0,yp=0;
            for(int i=0;i<int(a.p.size());i++){
                auto u=x.z[a.p[i]],v=y.z[a.q[i]];
                assert((u.pay||v.pay)&&(u.wide||v.wide));
                b.doubles+=(u.pay&&v.pay)*a.w;
                xp+=u.pay;yp+=v.pay;
            }
            if(xp&&xp<int(a.p.size())){++b.middle;b.joins+=a.w;}
            assert(xp+yp>=int(a.p.size()));
        }
        for(auto& p:x.z)b.ps+=p.pay;
        for(auto& p:y.z)b.qs+=p.pay;
        for(auto t:{&x,&y})for(auto p:t->z){
            b.wide+=p.wide;b.lift+=p.cells*p.wide;
            b.cells+=p.cells*p.pay;
        }
        assert(b.ps+b.qs==b.matched);
        return b;
    }
};
}
