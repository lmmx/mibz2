#pragma once
#include "countsets.hpp"
namespace trialcount {
using namespace countsets;
struct Interval {
    u left=0,right=0;
    u width()const{return right-left;}
    bool hits(u x)const{return x-left<width();}
};
struct Cover {
    Interval low,upper;
    bool hits(u x)const{return low.hits(x)||upper.hits(x);}
    u width()const{return low.width()+upper.width();}
    bool valid(u n)const{
        return !low.left&&low.right<=upper.left&&upper.left<=upper.right&&upper.right<=n;
    }
};
struct BoundaryCount{
    const Bounds&b;
    V<u> live;
    u base=0,count=0;
    mutable u queries=0,calls=0;
    explicit BoundaryCount(const Bounds&a):b(a){
        for(u c:a.alphabet)if(auto m=a.num[c]){
            base+=iterate(c,0);count+=m;live.push_back(c);
        }
    }
    u iterate(u c,u t)const{
        for(u j=0;j<4;j++)t=b.c[c]+b.count(c,t);
        return t;
    }
    u prefix(u t)const{
        u r=0;queries++;calls+=live.size()*4;
        for(u c:live)r+=iterate(c,t);
        assert(r>=base&&r<=base+count&&r<=base+t);return r-base;
    }
    bool verify(Cover s)const{
        if(!s.valid(b.n)||s.width()!=count)return false;
        if(prefix(s.low.right)!=s.low.right)return false;
        return !s.upper.width()||(prefix(s.upper.left)==s.low.right&&prefix(s.upper.right)==count);
    }
    bool histogram(Cover&s)const{
        if(!count){s={};return true;}
        u lo=b.c[10],hi=b.c[11],end=b.c[32];
        if(lo+end-hi>count||end<count)return false;
        s={{0,count-(end-hi)},{hi,end}};
        return verify(s);
    }
    // Recover any two-interval set beginning with a prefix.
    bool decode(Cover&s)const{
        u lo=0,hi=count;
        while(lo<hi){
            u q=lo+(hi-lo+1)/2;
            if(prefix(q)==q)lo=q;
            else hi=q-1;
        }
        u p=lo;
        if(p==count){s={{0,p},{p,p}};return true;}
        hi=b.n;
        while(lo<hi){
            u q=lo+(hi-lo+1)/2;
            if(prefix(q)==p)lo=q;
            else hi=q-1;
        }
        s={{0,p},{lo,lo+count-p}};
        return verify(s);
    }
};
}
