#pragma once
#include "../tally/inventory.hpp"
namespace partial {
using namespace tally;
// All intervals in this file are closed.
struct Wire{
    int l,r,lo,hi;
    Wire mirror(int n)const{return {n-1-r,n-1-l,-hi,-lo};}
};
struct Cost{
    // least first step on [l,r] is c (j=0) or ceil((x-c)/j)
    int l,r,j,c;
    int at(int x)const{
        assert(l<=x&&x<=r);
        if(!j)return c;
        assert(x>c);
        return (x-c+j-1)/j;
    }
};
using Costs=vector<Cost>;
using Map=vector<Wire>;
struct Profile {
    Price atoms=0,per=0,overlaps=0,valid=0,images=0,final=0,nonempty=0,loops=0;
};
struct Sweep{
    Costs dest;
    int bot,cap;
    Profile& v;
    void add(int l,int r,int j,int c){
        if(l>r)return;
        assert(l>=bot&&r<=cap);
        ++v.images;
        if(!dest.empty()&&dest.back().l==r+1&&dest.back().j==j&&dest.back().c==c)dest.back().l=l;
        else dest.push_back({l,r,j,c});
    }
    // Every s in [a.l,a.r] can be used from the entire interval
    // s+a.at(s) through s+h. Its right end rises by one along the piece.
    void put(Cost a,int h){
        if(a.l>a.r)return;
        assert(a.at(a.r)<=h);
        ++v.valid;
        int l=max(bot,a.l+a.at(a.l)),r=min(cap,a.r+h);
        if(l>r)return;
        int b=a.r+a.at(a.r);
        add(max(l,b+1),r,1,a.r);
        add(l,min(r,b),a.j?a.j+1:0,a.c);
        cap=l-1;
    }
    void meet(Wire t,Cost p){
        ++v.overlaps;
        int l=max(t.l,p.l),r=min(t.r,p.r);
        int k=max(t.lo,1);
        if(l>r||t.hi<k)return;
        if(!p.j){
            k=max(k,p.c);
            if(k<=t.hi)put({l,r,0,k},t.hi);
        }else{
            int a=p.c+p.j*k,b=p.c+p.j*t.hi;
            put({max(l,a+1),min(r,b),p.j,p.c},t.hi);
            put({l,min(r,a),0,k},t.hi);
        }
    }
    Costs one(const Map& q,const Costs& previous){
        int i=int(q.size())-1,j=int(previous.size())-1;
        while(i>=0&&j>=0&&cap>=bot){
            auto t=q[i];auto p=previous[j];
            if(t.r>=p.l&&p.r>=t.l)meet(t,p);
            i-=t.l>=p.l;j-=p.l>=t.l;
        }
        std::reverse(dest.begin(),dest.end());
        v.per+=dest.size();
        return std::move(dest);
    }
};
inline Costs go(const Map& q,int n,int k,Profile& v){
    assert(k>=1&&!q.empty());
    Costs m{{q.front().l,q.back().r,0,0}};
    for(int d=1;d<=k;d++){
        int l=d<k?q.front().l:0,h=d<k?q.back().r:n-1;
        m=Sweep{{},l,h,v}.one(q,m);
        if(m.empty())break;
    }
    v.final+=m.size();
    return m;
}
inline Map mirror(const Map& q,int n){
    Map r;r.reserve(q.size());
    for(auto i=q.rbegin();i!=q.rend();i++)r.push_back(i->mirror(n));
    return r;
}
inline Map given(const Inv& m,int a){
    Map q;
    for(auto t:m.q[a]){
        int l=m.c[a]+t.at,r=l+t.total-1;
        q.push_back({l,r,m.left(t)-l,m.right(t)-1-r});
    }
    return q;
}
inline int name(const Map& q,int x) {
    auto it=std::lower_bound(q.begin(),q.end(),x,[](Wire t,int y){return t.r<y;});
    assert(it!=q.end()&&it->l<=x);
    return it-q.begin();
}
struct Possible {
    Costs right,left,still;
    int n;
    Possible(const Map& q,int n,int k,Profile& v):right(go(q,n,k,v)),left(go(mirror(q,n),n,k,v)),n(n){
        v.atoms+=q.size();
        for(auto t:q)if(t.lo<=0&&0<=t.hi){
            ++v.loops;
            still.push_back({t.l,t.r,0,0});
        }
        v.nonempty+=!right.empty()||!left.empty()||!still.empty();
    }
    static bool has(const Costs& e,int l,int r){
        auto p=std::lower_bound(e.begin(),e.end(),l,[](Cost c,int x){return c.r<x;});
        return p!=e.end()&&p->l<=r;
    }
    bool any(int l,int r)const {
        return has(right,l,r)||has(left,n-1-r,n-1-l)||has(still,l,r);
    }
};
} // partial
