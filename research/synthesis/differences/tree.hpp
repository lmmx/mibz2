#pragma once
#include "../diagonal/test.hpp"
#include <set>
#include <queue>

namespace tree {
using namespace diag;
// A full orbit is a promise only for the geometry oracle. The separate
// presentation checker tests arbitrary inputs, including singular ones.
struct Truth {
    int n,p,stop;
    vector<int> next,prev,row,pos;
    Bytes f;
    explicit Truth(const Column& c):n(c.n),p(c.primary),next(n),prev(n),pos(n,-1),f(n){
        for(auto r:c.runs)for(int j=0;j<r.len;j++){
            int x=r.dest+j,y=r.source+j;
            next[x]=y;prev[y]=x;f[x]=r.symbol;
        }
        int x=p;
        do {pos[x]=row.size();row.push_back(x);x=next[x];}while(x!=p);
        stop=prev[p];
    }
    int count(const vector<int>& par)const{
        int k=n-1;
        for(int v=1;v<n;v++){
            int u=par[v];
            assert(0<=u && u<v);
            if(u!=stop && v!=stop && f[u]==f[v] && par[next[v]]==next[u]) --k;
        }
        return k;
    }
};
inline vector<int> line(int n){
    vector<int> b(n);std::iota(b.begin(),b.end(),-1);return b;
}
struct Best{
    vector<int> par;
    int k=0;
    long long cmp=0;
    explicit Best(const Truth& z):par(z.n,-1){
        int n=z.n;
        assert(n==int(z.row.size()));
        // Cyclic Kasai via P. Count letter comparisons without pretending this
        // oracle is the compressed algorithm.
        vector<int> lcp(n);
        int h=0;
        for(int v:z.row){
            if(!v){h=0;continue;}
            int i=z.row[(z.pos[v]+h)%n],j=z.row[(z.pos[v-1]+h)%n];
            for(;;){
                ++cmp;
                if(z.f[i]!=z.f[j])break;
                i=z.next[i];j=z.next[j];++h;assert(h<n);
            }
            lcp[v]=h;
            if(h)--h;
        }
        int best=-1,candidate=-1;
        vector<int> who(n),d(n);
        for(int v=1;v<n;v++){
            int remaining=n-1-z.pos[v-1];
            if(remaining>=best){best=remaining;candidate=v-1;}
            best=std::min(best,lcp[v]);
            who[v]=candidate;d[v]=std::min(best,n-1-z.pos[v]);
        }
        if(n<=80)for(int v=1;v<n;v++){
            int hmax=0;
            for(int u=0;u<v;u++){
                int t=0;
                for(int i=u,j=v;i!=z.stop && j!=z.stop && z.f[i]==z.f[j];i=z.next[i],j=z.next[j])++t;
                hmax=std::max(hmax,t);
            }
            assert(d[v]==hmax);
        }
        int cost=0;
        for(int t=0;t<n;){
            int v=z.row[t];
            if(v==0){++t;continue;}
            ++k;
            int len=1+d[v],u=who[v];
            assert(t+len<=n);
            t+=len;
            while(len--){
                assert(v>u&&par[v]<0);par[v]=u;
                if(len)assert(v!=z.stop&&u!=z.stop&&z.f[v]==z.f[u]);
                v=z.next[v];u=z.next[u];++cost;
            }
        }
        assert(cost==n-1 && z.count(par)==k);
        if(n<=12){
            vector<int> dp(n+1,n);
            dp[n]=0;
            for(int i=n-1;i>=0;--i){
                int v=z.row[i];
                if(v==0){dp[i]=dp[i+1];continue;}
                for(int x=1;x<=1+d[v];x++)dp[i]=std::min(dp[i],1+dp[i+x]);
            }
            assert(dp[0]==k);
        }
    }
};
inline uint32_t salt(uint32_t x){
    x*=0x9e3779b9u;x^=x>>16;x*=0x85ebca6bu;return x>>31;
}
// u is the F start of a run, x its L start. Both must be nonzero.
// target must be a source of some F strip so its own outgoing
// comparison was already broken in the line.
struct Switches {
    struct Arc {int u,x,donor;};
    vector<Arc> q;
    int probes=0;
    explicit Switches(const Column& c){
        Cuts first=counts(c),last;last.fill(-1);
        int stop=-1;
        vector<uint64_t> tag((c.n+63)/64);
        for(auto r:c.runs){
            tag[r.dest>>6]|=1ull<<(r.dest&63);
            if(r.source<=c.primary && c.primary<r.source+r.len)stop=r.dest+c.primary-r.source;
        }
        assert(stop>=0);
        for(auto r:c.runs){
            int u=r.dest,x=r.source,a=r.symbol;
            if(u>first[a] && u!=stop && u-1!=stop){
                ++probes;
                if((tag[x>>6]>>(x&63))&1){
                    assert(last[a]>=0 && last[a]+1<x);
                    q.push_back({u,x,last[a]});
                }
            }
            last[a]=x+r.len-1;
        }
    }
    vector<int> modify(const Truth& z,int arm,int& used)const{
        auto par=line(z.n);used=0;
        auto pick=[&](Arc a){par[a.x]=a.donor;++used;};
        if(arm==0)for(auto a:q){
            if(salt(a.u)<salt(a.x))pick(a);
        }
        if(arm==1){
            vector<bool> seen(z.n);
            for(auto a:q)if(!seen[a.x]&&!seen[a.u]){
                seen[a.x]=seen[a.u]=true;pick(a);
            }
        }
        if(arm==2){
            vector<int> next(z.n,-1);
            vector<bool> has(z.n);
            for(int i=0;i<int(q.size());i++){
                auto a=q[i];next[a.u]=i;has[a.x]=true;
            }
            int reached=0;
            for(auto a:q)if(!has[a.u]){
                for(int j=next[a.u],t=0;j>=0;j=next[q[j].x],t++){
                    if(!(t&1))pick(q[j]);
                    ++reached;
                }
            }
            assert(reached==int(q.size()));
        }
        return par;
    }
};
}
