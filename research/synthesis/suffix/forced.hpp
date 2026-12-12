#pragma once
#include "order.hpp"
#include "../anonymous/test_tape.hpp"
namespace forced {
using namespace directions;
struct Sets {
    vector<int> p;
    explicit Sets(int n):p(n){std::iota(p.begin(),p.end(),0);}
    int root(int i){return p[i]==i?i:p[i]=root(p[i]);}
};
// In the compressed zero-row return a path begins at 2i and ends at h[i].
// The next, as yet free, arrow is from m+j to 2i for a selected i.
inline Column family(int m){
    assert(m>=12);
    Bytes z;vector<int> order(m),h;
    std::iota(order.begin(),order.end(),0);
    for(int i=0;i<m;i++){
        z.push_back(1);z.push_back(0);
        int v=2*i;while(v<m)v=2*v+1;
        h.push_back(v-m);
    }
    Sets d(m);
    for(int q=m;q>0;q--){
        int j=m-q;
        int k=q>=12?(2*q+2)/3:1;
        if(q>1&&d.root(j)==d.root(h[order[k%q]]))++k;
        assert((q>=12&&k<=q-2)||(q<12&&k<=q));
        z.insert(z.end(),k,1);z.push_back(0);
        std::rotate(order.begin(),order.begin()+k,order.end());
        int u=d.root(j),v=d.root(h[order[0]]);
        assert((u==v)==(q==1));
        d.p[u]=v;
        order.erase(order.begin());
    }
    return from(z,0);
}
}
