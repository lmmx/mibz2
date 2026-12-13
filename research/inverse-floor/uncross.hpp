#pragma once
#include "payload.hpp"
namespace uncross {
using namespace payload;
struct End{
    u gap,a,c,weight;
    bool crosses(const End&e)const{
        auto x=std::minmax(a,c),y=std::minmax(e.a,e.c);
        return (x.first<y.first&&y.first<x.second&&x.second<y.second)||
            (y.first<x.first&&x.first<y.second&&y.second<x.second);
    }
};
struct Chains{
    u n=0;
    V<u> lf,weight,terminal;
    V<End> ends;
    void build(const Bytes&l,const V<u>&time){
        n=l.size();assert(n&&time.size()==n);
        lf.resize(n);weight.assign(n,1);terminal.assign(n,inf);ends.clear();
        std::array<u,256> freq{};
        for(b a:l)freq[a]++;
        std::exclusive_scan(freq.begin(),freq.end(),freq.begin(),0u);
        for(u i=0;i<n;i++)lf[i]=freq[l[i]]++;
        // Start just after the last row in LF order. No gap
        // can cross that break, so all contributions are ready.
        u sum=0,x=lf[n-1];
        for(u step=1;step<n;step++){
            assert(x+1<n);
            if(l[x]==l[x+1]){
                assert(lf[x+1]==lf[x]+1&&weight[lf[x]]==1);
                weight[lf[x]]+=weight[x];
            }else{
                ends.push_back({x,time[x],time[x+1],weight[x]});
                sum+=weight[x];
            }
            x=lf[x];
        }
        assert(x==n-1&&sum+1==n);
    }
    void labels(const Bytes&l){
        for(auto&e:ends)terminal[e.gap]=e.gap;
        V<u> psi(n);
        for(u i=0;i<n;i++)psi[lf[i]]=i;
        for(u i=psi[n-1];i+1<n;i=psi[i])if(l[i]==l[i+1]){
            assert(terminal[lf[i]]!=inf);
            terminal[i]=terminal[lf[i]];
        }
    }
};
struct Unit{
    u node,a,rev,weight;
    auto operator<=>(const Unit&)const=default;
};
struct Bound{
    V<Unit> items;
    V<u> best,id;
    u n=0,groups=0,first=0,largest=0;
    // Each split's chords all bridge the two halves.
    // Weakly decreasing right endpoint when read by left.
    u price(u size,const V<End>&ends,u rotate,bool count=false){
        n=size;items.clear();
        u pad=std::bit_ceil(n);
        for(auto&e:ends){
            u a=e.a>=rotate?e.a-rotate:e.a+n-rotate;
            u c=e.c>=rotate?e.c-rotate:e.c+n-rotate;
            if(a>c)std::swap(a,c);
            assert(a<c&&c<n);
            u x=wide(a)*pad/n,y=wide(c)*pad/n;
            u node=(pad+x)>>std::bit_width(x^y);
            items.push_back({node,a,n-c,count?1u:e.weight});
        }
        std::sort(items.begin(),items.end());
        best.resize(n+1);id.assign(n+1,0);
        u prev=0,score=0,total=0;groups=first=largest=0;
        for(auto&t:items){
            if(prev!=t.node){
                total+=score;if(prev==1)first=score;
                groups++;prev=t.node;score=0;assert(prev);
            }
            u prior=0;
            for(u i=t.rev;i;i-=i&-i)if(id[i]==prev)prior=std::max(prior,best[i]);
            u next=prior+t.weight;score=std::max(score,next);
            largest=std::max(next,largest);
            for(u i=t.rev;i<=n;i+=i&-i){
                if(id[i]!=prev){id[i]=prev;best[i]=0;}
                best[i]=std::max(next,best[i]);
            }
        }
        if(prev==1)first=score;
        return total+score;
    }
};
}
