#pragma once
#include <algorithm>
#include <cassert>
#include <cstdint>
#include <numeric>
#include <vector>
namespace rotor {
using U=uint32_t;
using A=std::vector<U>;
using B=std::vector<uint8_t>;
inline U first(const B &s,bool value=true){
    return std::find(s.begin(),s.end(),value)-s.begin();
}
// For each decision i, the native position whose answer becomes its link.
// A nonempty selection rotates the answers of selected positions by one.
inline A owner(const B&s){
    U n=s.size(),h=first(s);
    A out(n);
    for(U i=n;i-->0;){
        out[i]=s[i]?h:i;
        if(s[i])h=i;
    }
    return out;
}
// An address after any switch is consumed at the previous switch. The first
// two grants are the mark and the position following the first switch.
inline A release(const B &s){
    U n=s.size(),last=n;
    A ready(n,n);
    for(U i=0;i+1<n;i++){
        ready[i+1]=s[i]?last:i;
        if(s[i])last=i;
    }
    return ready;
}
// Every rank q in 1..f has a supplied horizon H(q)>=q. A slot at x may
// use the native edges between it and the next selected slot inclusive,
// but only if all their ranks are within the source's horizon.
inline B greatest(const A &q,const A &h){
    U n=q.size(),a=std::max_element(q.begin(),q.end())-q.begin(),r=q[a];
    B s(n);
    for(U k=n;k>0;k--){
        U i=(a+k-1)%n;
        s[i]=r<=h[q[i]];
        if(s[i])r=q[i];
    }
    assert(s[a]&&r==q[a]);
    return s;
}
inline bool fits(const A &q,const A &h,const B &s){
    U n=s.size(),k=first(s),a=k;
    if(k==n)return true;
    for(U t=1;t<=n;t++){
        U j=(a+t)%n;
        if(q[j]>h[q[k]])return false;
        if(s[j])k=j;
    }
    return true;
}
inline B recent(const A &q,const A &h){
    U seen=0;
    B s;
    for(auto j:q){
        seen=std::max(seen,j);
        s.push_back(seen<h[j]||h[j]==h.size()-1);
    }
    return s;
}
inline A range(U n,U w){
    A h(n+1);
    for(U j=0;j<=n;j++)h[j]=std::min(n,j+w);
    return h;
}
} // namespace rotor
