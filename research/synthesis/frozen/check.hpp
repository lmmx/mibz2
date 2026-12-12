#pragma once
#include "core.hpp"
#include "../anonymous/test_tape.hpp"
namespace frozen {
inline Bytes finish(const Bytes& x){
    Bytes b;int last=-1,k=0;
    for(int a:x){
        if(k==4){b.insert(b.end(),a,Byte(last));last=-1;k=0;}
        else{k=last==a?k+1:1;last=a;b.push_back(a);}
    }
    assert(k!=4);return b;
}
// Only for audits. Enumerate every surviving slot and gap to
// check stationarity, shape, charges and the original marked orbit.
inline void audit(const Network& h, const Column& c,int depth){
    auto& a=h.in.a[0];auto& f=h.in.a[1];int n=c.n;
    vector<int> l(n,-1),r(n,-1),edges(n,-1);
    vector<int> y(n,-1);
    int m=0,v=0,e=0,sum=0;
    for(int i=0;i<int(h.v.size());i++){
        auto z=h.v[i];if(!z.w)continue;
        ++v;++e;
        for(int t=0;t<z.w;t++){
            int u=z.l+t,q=z.f+t;
            assert(l[u]==-1&&r[q]==-1);
            l[u]=i;r[q]=i;++m;e+=t&&a.cut(u);
        }
        assert(h.d[0].id[z.l]==i&&h.d[1].id[z.f]==i);
        sum+=h.words.len(z.word)*z.w;
    }
    assert(sum==n&&v==h.b.vertices&&m==h.b.slots&&e==h.b.edges);
    for(int i=0;i<n;i++)if(r[i]>=0){
        int t=f.project(i);assert(l[t]>=0&&a.project(t)==i);
        auto x=h.v[r[i]],z=h.v[l[t]];
        assert((x.f==i||f.cut(i))==(z.l==t||a.cut(t)));
        y[x.l+i-x.f]=t;
    }
    int gaps=0;
    for(int start:h.heads){
        int x=start,k=0;
        assert(l[x]>=0&&a.cut(x)&&h.v[l[x]].l<x);
        while(true){
            assert(edges[x]<0);edges[x]=start;
            auto z=h.v[l[x]];
            assert(z.l<x);++gaps;++k;
            if(f.cut(z.f+x-z.l))break;
            x=y[x];
        }
        assert(k>depth);
    }
    assert(gaps==m-v);
    Dense ref(c);int cur=c.primary,seen=0,at=c.primary;
    for(int i=0;i<m;i++){
        if(i)assert(cur!=c.primary);
        auto z=h.v[l[cur]];
        Bytes out;h.words.spell(z.word,out);
        for(int k:out){assert(k==ref.f[at]);at=ref.psi[at];++seen;}
        cur=y[cur];
    }
    assert(cur==c.primary&&seen==n);
}
}
