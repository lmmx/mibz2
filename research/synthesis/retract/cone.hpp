#pragma once
#include "../lengths/source.hpp"
namespace back {
using namespace codeword;
// A canonical code has a consecutive range at each length. Precompute
// all allowed lengths immediately to the left of a bit boundary.
struct In {
    unsigned mask;
    int min_len=32,max_len=0;
    vector<unsigned> pred;
    In(const Tree& t) {
        int m=*std::max_element(t.lengths.begin(),t.lengths.end());assert(m<21);
        pred.resize(1<<m);
        mask=pred.size()-1;
        for(int s=0;s<t.end();s++){
            int len=t.lengths[s];
            for(unsigned x=t.codes[s];x<=mask;x+=1u<<len)pred[x]|=1u<<len;
            min_len=std::min(min_len,len);
            max_len=std::max(max_len,len);
        }
    }
};
struct State {
    int x,m,depth; // bit start, matched suffix count (auditor), length
};
struct Probe {
    long long access=0,edges=0,peaks=0;
    int single=-1,first=-1; // furthest depth with single and at least 1/2 match
};
template<class B,class F>
Probe run(const B& b,const vector<In>& a,int lo,int hi,int stop,F report){
    // lo, hi inclusive range of possible ordinal of EOB, zero based
    assert(0<=stop&&stop<=lo&&lo<=hi&&hi<int(b.which.size())*50);
    // necessary bit-length inequality from header to every start
    int floor=b.pos[0],ceil=floor;
    for(int j=0;j<hi;){
        int c=std::min(50,hi-j);
        auto& r=a[b.which[j/50]];
        floor+=c*r.min_len; ceil+=c*r.max_len;
        j+=c;
    }
    auto& p=b.pos;int end=p.back(),n=b.code.size();
    assert(lo<n&&n<=hi+1);
    vector<State> u,v; Probe cost;
    for(int i=hi;i>=stop;i--){
        int g=b.which[i/50];
        auto& r=a[g]; auto& t=b.trees[g];
        int e=t.lengths.back();
        cost.access+=u.size();
        v.clear();
        if(i>=lo&&floor<=end-e&&end-e<=ceil&&b.prefix(end-e,e)==t.codes.back()){
            v.push_back({end-e,int(end-e==p[n-1]),1});
        }
        // Lower ordinal path x--y has a deterministic future. Two
        // distinct ys can never offer the same x at this ordinal.
        for(auto [y,d,h]:u){
            auto m=r.pred[b.prefix(y-20,20)&r.mask];
            cost.edges+=__builtin_popcount(m);
            while(m){
                int x=y-__builtin_ctz(m);
                m&=m-1;
                if(x<floor||x>ceil)continue;
                int z=d;
                if(h==d && d<n && x==p[n-d-1] &&
                      t.lengths[b.code[n-d-1]]==y-x &&
                      t.codes[b.code[n-d-1]]==b.prefix(x,y-x))++z;
                v.push_back({x,z,h+1});
            }
        }
        v.swap(u);
        cost.peaks=std::max(cost.peaks,(long long)u.size());
        if(i<=lo){
            assert(!u.empty());
            auto [x,h,d]=*std::min_element(u.begin(),u.end(),[](auto l,auto r){return l.m<r.m;});
            if(u.size()==1)cost.single=n-i;
            if(2*h>=n-i)cost.first=n-i;
            if(report(i,u,h,cost)){
                int seen=0;
                for(auto [x1,m,e1]:u)if(x1==p[i]){
                    assert(m==n-i&&e1==m);seen++;
                }
                assert(seen==1);
            }
        }
        if(i>stop){
            int k=b.which[(i-1)/50];
            floor-=a[k].min_len;ceil-=a[k].max_len;
        }
    }
    return cost;
}
}
