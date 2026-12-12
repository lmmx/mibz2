#pragma once
#include "circle.hpp"
#include "../diagonal/test.hpp"
namespace bank {
using namespace diag;
struct Strip {int x,y,w,a;};
struct Band {int l,f,w;};
struct Shape {
    int n,p,m;
    vector<Strip> h;
    vector<Band> b;
    vector<Word> path;
    explicit Shape(const Column& c,int limit):n(c.n),p(c.primary),m(n){
        auto pos=counts(c);
        for(auto z:c.runs){
            int x=z.source,y=pos[z.symbol];pos[z.symbol]+=z.len;
            if(z.len<=limit)continue;
            auto put=[&](int l,int r){
                if(l<r){h.push_back({x+l,y+l,r-l,z.symbol});m-=r-l;}
            };
            if(x<=p&&p<x+z.len){put(0,p-x);put(p-x+1,z.len);}
            else put(0,z.len);
        }
        assert(m>0);
    }
    // Supply complete words by tracing distinct bands, retaining
    // maximal portions with a constant strip itinerary.
    bool recover(){
        vector<int> z(n,-1),f(n,-1);
        for(int i=0;i<int(h.size());i++){
            auto a=h[i];
            for(int j=0;j<a.w;j++){z[a.x+j]=i;f[a.y+j]=i;}
        }
        vector<int> end(n);
        for(int x=n-1;x>=0;x--)end[x]=(x==n-1||z[x]!=z[x+1])?x+1:end[x+1];
        int debt=n-m;
        for(int y=0;y<n;){
            if(f[y]>=0){++y;continue;}
            int hi=y+1;
            while(hi<n&&f[hi]<0)++hi;
            while(y<hi){
                int x=y,w=hi-x;
                Word v;
                for(;;){
                    int i=z[x];w=std::min(w,end[x]-x);if(i<0)break;
                    v.push_back(i);if(int(v.size())>debt)return false;
                    x+=h[i].y-h[i].x;
                }
                if(int(v.size())>debt/w)return false;
                debt-=w*v.size();path.emplace_back(std::move(v));
                b.push_back({x,y,w});y+=w;
            }
        }
        return !debt;
    }
    vector<Word> bytes()const{
        auto w=path;
        for(auto& v:w)for(auto& j:v)j=h[j].a;
        return w;
    }
};
}
