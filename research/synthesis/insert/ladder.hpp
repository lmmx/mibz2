#pragma once
#include "records.hpp"
namespace ladder {
using namespace disclose;
// Add k binary chains of length ceil(log2 k) after the original rows.
// Every physical tail slot is an exit. An arbitrary return to the k
// holes can be specified. These are the first k nonzero F slots.
// At any later stage of a chain the order is the lexicographic
// order of its remaining binary digits with a low terminal keyed
// by the target. This makes the desired successor stable.
inline Column make(int m){
    assert(m>=2);
    vector<int> rows(2*m,-1),dest,holes;
    for(int i=0;i<m;i++){
        if(i)rows.push_back(-1);
        for(int j=0;j<2*m-1-i;j++){
            dest.push_back(rows.size());
            rows.push_back(0);
        }
    }
    int zeros=dest.size(),base=rows.size(),k=base-zeros;
    for(int i=0;i<base;i++)if(rows[i]<0)holes.push_back(i);
    assert(int(holes.size())==k&&k==3*m-1);
    vector<int> target(k,-1);
    for(int i=0;i<k;i++){
        int x=holes[i];
        while(x<zeros){assert(dest[x]>x);x=dest[x];}
        assert(target[x-zeros]<0);target[x-zeros]=holes[(i+1)%k];
    }
    int h=0;
    while((1<<h)<k)++h;
    struct Node {int start,depth;};
    vector<Node> u;
    for(int i=0;i<k;i++)for(int j=0;j<h;j++)u.push_back({i,j});
    auto label=[&](int x,int j){return 2+((x>>(h-1-j))&1);};
    std::sort(u.begin(),u.end(),[&](Node a,Node b){
        for(int i=a.depth,j=b.depth;;i++,j++){
            if(i==h&&j==h)return target[a.start]<target[b.start];
            if(i==h||j==h)return i==h;
            if(label(a.start,i)!=label(b.start,j))return label(a.start,i)<label(b.start,j);
        }
    });
    vector<int> address(h*k);
    rows.resize(base+k*h,-1);dest.resize(rows.size(),-1);
    for(int i=0;i<int(u.size());i++)address[u[i].start*h+u[i].depth]=base+i;
    for(int i=0;i<k;i++){
        dest[zeros+i]=address[i*h];
        for(int j=0;j<h;j++){
            int a=i*h+j;
            dest[address[a]]=j==h-1?target[i]:address[a+1];
        }
    }
    for(int i=zeros;i<base;i++)rows[dest[i]]=1;
    for(int i=0;i<int(u.size());i++)rows[dest[base+i]]=label(u[i].start,u[i].depth);
    Bytes l;
    for(int x:rows){assert(x>=0&&x<4);l.push_back(x);}
    auto c=from(l,0);Dense a(c);
    assert(a.psi==dest&&a.period==c.n);
    return c;
}
}
