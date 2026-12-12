#pragma once
#include "../junctions/peel.hpp"
namespace forced {
using namespace junctions;
struct DSU {
    vector<int> a;
    explicit DSU(int n):a(n){std::iota(a.begin(),a.end(),0);}
    int root(int i){
        while(i!=a[i]){a[i]=a[a[i]];i=a[i];}
        return i;
    }
    bool add(int i,int j){
        i=root(i);j=root(j);
        if(i==j)return false;
        a[i]=j;return true;
    }
};
struct Chain {
    int a,k,m,n,merges=0;
    Bytes l;
    int source(int j)const{return j?j*(m+1):0;}
    int target(int i)const{return m+i*(m+1);}
    int route(int j)const{return (j%(k/a))*a+j/(k/a);}
    explicit Chain(int alphabet,int steps,int width):a(alphabet),k(steps),m(width),n((m+1)*k+m-1){
        assert(a>=3&&a+6<=256&&k%a==0&&m>=k);
        vector<char> seen(k);
        int x=0;
        for(int t=0;t<k;t++){
            assert(x<k&&!seen[x]);seen[x]=true;x=route(x)+1;
        }
        assert(x==k);
        for(int i=0;i<m;i++)l.push_back(Byte(a+i%6));
        for(int i=0;i<k;i++){
            if(i)l.push_back(Byte((i+1)%a));
            l.insert(l.end(),m,Byte(i%a));
        }
        assert(int(l.size())==n);
        // The tail sends its slots to U in stable order. To merge
        // cycles of the return on U it suffices to swap adjacent
        // destinations in two matchings of the path on U.
        Dense d(from(l,0));DSU parts(m);
        for(int j=0;j<k;j++)for(int t=0;t<m;t++)
            assert(d.psi[source(j)+t]==target(route(j))+t);
        vector<char> hit(n);
        for(int i=0;i<m;i++){
            int y=i;
            while(y<n-m){
                assert(!hit[y]);hit[y]=true;
                y=d.psi[y];
            }
            assert(!hit[y]);hit[y]=true;
            assert(d.psi[y]<m);
            parts.add(i,d.psi[y]);
        }
        assert(std::all_of(hit.begin(),hit.end(),[](char z){return bool(z);}));
        for(int p:{0,1})for(int i=p;i+1<m;i+=2){
            if(parts.add(i,i+1)){++merges;std::swap(l[i],l[i+1]);}
        }
        for(int i=0;i+1<m;i++)assert(l[i]!=l[i+1]);
        auto c=from(l,0);assert(int(c.runs.size())==m+2*k-1);
        Dense z(c);assert(z.period==n);
    }
};
}
