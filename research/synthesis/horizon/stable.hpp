#pragma once
#include "../diagonal/test.hpp"
#include <bits/stdc++.h>
namespace stable {
using namespace std;
// Do not supply the final column destinations. All coordinates
// are relative to the histogram of the currently seen prefix.
struct Wire {int x,w,a;};
struct Front {
    int n=0,p=-1,a0=-1,cap=0;
    vector<Wire> r;
    void append(int a,int w){
        if(w>0){r.push_back({n,w,a});n+=w;}
    }
};
struct Bound {
    int l,h,w;
    int end()const{return l+w;}
};
struct Cert {
    const Front& c;
    vector<Bound> y;
    vector<int> f,b;
    vector<int> fdir,bdir;
    vector<int> ord;
    int edge(int x)const{
        if(x<0||x>=c.n)return -1;
        return int(upper_bound(c.r.begin(),c.r.end(),x,[](int a,Wire z){return a<z.x;})-c.r.begin())-1;
    }
    explicit Cert(const Front& a):c(a),y(c.r.size()),f(y.size(),-1),b(f),fdir(f),bdir(f),ord(y.size()){
        int n=c.r.size(),gap=c.cap-c.n;
        array<int,257> next{},rank{};
        for(auto t:c.r){next[t.a+1]+=t.w;++rank[t.a+1];}
        partial_sum(next.begin(),next.end(),next.begin());
        partial_sum(rank.begin(),rank.end(),rank.begin());
        for(int i=0;i<n;i++){
            auto t=c.r[i];int k=t.a;
            y[i]={next[k],next[k]+(k==c.a0?0:gap),t.w};
            next[k]+=t.w;ord[rank[k]++]=i;
        }
        // Every extreme right end y.l+y.w is encountered once
        // in nondecreasing order. No rank/select index needed.
        int j=0,m=0;
        for(int i:ord){
            auto v=y[i];
            while(j<n&&c.r[j].x+c.r[j].w<v.end())++j;
            assert(j<n);
            auto z=c.r[j];int e=z.x+z.w;
            if(v.h+v.w<=e){
                fdir[i]=j;
                if(v.l>=z.x)f[i]=j;
            }
            while(m<n&&c.r[m].x+c.r[m].w<v.end()){
                auto u=c.r[m];
                if(v.h<u.x+u.w){
                    bdir[m]=i;
                    if(v.h<=u.x)b[m]=i;
                }
                ++m;
            }
        }
    }
    // Fixed trailing raw letters in reverse order. For varying
    // prefix lengths charge only what is already known to exist.
    vector<int> suffix()const{
        int l=c.p,h=l;
        vector<int> result;
        for(int step=0;step<c.n;step++){
            int i=edge(l);
            if(i<0)break;
            int j=i;
            while(j+1<int(c.r.size())&&c.r[j+1].a==c.r[i].a)++j;
            if(h>=c.r[j].x+c.r[j].w)break;
            auto z=c.r[i];
            result.push_back(z.a);
            l+=y[i].l-z.x;h+=y[i].h-z.x;
        }
        return result;
    }
};
inline int safe(const vector<int>& a){
    int n=int(a.size());
    for(int i=0;i<n;i++){
        int j=i+2;
        while(j<min(i+5,n)&&a[j]==a[i+1])++j;
        if(j>=min(i+5,n))return i;
    }
    return n;
}
}
