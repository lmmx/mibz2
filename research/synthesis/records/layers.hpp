#pragma once
#include "../recency/local.hpp"
namespace records{
using namespace recency;
using VI=vector<int>;
struct Outputs{VI hit,labels,claim;};
inline Outputs direct(const Bytes&r,int m){
    int n=r.size();
    Outputs o{VI(n),VI(n+m),VI(n)};
    VI stack(m),levels(m+1);
    for(int i=0;i<m;i++)stack[i]=-i-1;
    for(int i=0;i<n;i++){
        int a=r[i];assert(a<m);
        int p=stack[a],depth=1;
        o.hit[i]=p;
        while(levels[depth]>p+m)depth++;
        assert(depth<=m);
        levels[depth]=p+m+1;
        o.claim[i]=o.labels[p+m]=depth;
        std::copy_backward(stack.begin(),stack.begin()+a,stack.begin()+a+1);stack[0]=i;
    }
    return o;
}
template<class F>Outputs waves(const Bytes&r,int m,F record){
    int n=r.size();
    Outputs o{VI(n),VI(n+m),VI(n)};
    VI row(n),time(n+m);
    std::iota(row.begin(),row.end(),0);
    std::iota(time.begin(),time.end(),-m);
    int depth=0;
    while(!row.empty()){
        int high=-1,nr=0,nt=0,p=0;
        depth++;
        for(int j=0;j<int(row.size());j++){
            int i=row[j],x=j+(m-1-r[i]);assert(x>=0&&x<int(time.size()));
            if(x>high){
                high=x;int t=time[x];o.hit[i]=t;
                o.claim[i]=o.labels[t+m]=depth;
                while(p<x)time[nt++]=time[p++];
                p++;
            }else row[nr++]=i;
        }
        while(p<int(time.size()))time[nt++]=time[p++];
        record(depth,int(row.size())-nr);
        assert(nt==m+nr&&depth<=m);
        time.resize(nt);row.resize(nr);
    }
    return o;
}
inline VI stairs(const Bytes&r,int m){
    int n=r.size();VI h(m,m),claim(n);
    for(int i=0;i<n;i++){
        int k=r[i],d=0;
        while(h[d]<=k){++h[d];d++;}
        h[d]=k+1;claim[i]=d+1;
        assert(d+1<=m&&(d==0||h[d]>=h[d-1]));
    }
    return claim;
}
struct Data{
    int n=0,high=0;
    VI nr;
    long long cost=0;
    explicit Data(int m):nr(m+1){}
    void take(int d,int k){high=d;nr[d]=k;n+=k;cost+=int64_t(d)*k;}
};
}
