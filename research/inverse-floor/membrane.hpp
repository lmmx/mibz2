#pragma once
#include "avoidance.hpp"
namespace membrane{
using namespace avoidance;
template<u unit>struct ScaledDual {
    static constexpr u nil=~0u;
    struct Node {
        u child=nil,parent=nil; // reverse implication, unbounded
        u fall=0,used=0,feed=0;
        int side=0; // signed flow from i to i+1
        u depth=0;
        b left=0,right=0,cap=0,cursor=0;
    };
    V<Node> row;
    V<u> sources,list,retained;
    u n=0,a=0,price=0,last=0,volume=0,full=0;
    struct Audit{u count=0,cuts=0,removed=0,cost=0,rounds=0,deep=0;wide visited=0;};
    void load(const Widths&w,u h,const Bytes&l,const V<u>&psi,u low){
        n=l.size();a=low;
        row.assign(n,{});sources.clear();list.clear();retained.clear();
        price=volume=0;full=a;
        for(u x=a;x<n;x++){
            auto&g=row[x];
            if(w.budget[x]<=h)continue;
            auto y=psi[x];
            if(y>=a){
                assert(w.budget[y]>h&&row[y].child==nil);
                row[y].child=x;g.parent=y;
            }
            g.left=x>a&&l[x-1]==l[x];g.right=x+1<n&&l[x]==l[x+1];
            if(g.left&&w.budget[x-1]<=h){g.left=0;g.cap++;}
            if(g.right&&w.budget[x+1]<=h){g.right=0;g.cap++;}
            // At least two neighbours in the contiguous eligible
            // group counting self. Both incident cuts cannot exist.
            assert(g.cap<=1);
            if(g.cap)sources.push_back(x);
            full++;
        }
    }
    u unpaid(u x)const{return row[x].cap*price-row[x].feed;}
    u target(u x,u k,u&capacity)const{
        const auto&r=row[x];int c=int(price);
        assert(k<4);
        switch(k){
        case 0:capacity=n;return r.child;
        case 1:capacity=c-r.side;return r.right?x+1:nil;
        case 2:if(!r.left)return nil;capacity=c+row[x-1].side;return x-1;
        default:if(r.parent==nil)return nil;capacity=row[r.parent].fall;return r.parent;
        }
    }
    bool wave(){
        for(u x:list)row[x].depth=0;
        list.clear();
        last=nil;
        auto discover=[this](u x,u t){
            auto&r=row[x];r.depth=t;r.cursor=0;list.push_back(x);
            if(r.used<unit)last=t;
        };
        for(u x:sources)if(unpaid(x))discover(x,1);
        for(u j=0;j<list.size();j++){
            auto x=list[j],t=row[x].depth;
            if(t>=last)break;
            for(u i=0;i<4;i++){
                u cap=0,z=target(x,i,cap);
                if(z!=nil&&cap&&!row[z].depth)discover(z,t+1);
            }
        }
        return last!=nil;
    }
    u send(u x,u amount){
        auto&r=row[x];
        if(r.depth==last){
            auto give=std::min(amount,unit-r.used);
            r.used+=give;return give;
        }
        u used=0;
        for(auto&k=r.cursor;k<4;k++){
            u cap=0,y=target(x,k,cap);
            if(y==nil||!cap||row[y].depth!=r.depth+1)continue;
            u moved=send(y,std::min(amount-used,cap));
            if(!moved)continue;
            if(!k)r.fall+=moved;
            else if(k==1)r.side+=int(moved);
            else if(k==2)row[y].side-=int(moved);
            else row[y].fall-=moved;
            used+=moved;
            if(used==amount)break;
        }
        return used;
    }
    Audit solve(u p){
        assert(p>=price);price=p;Audit w;
        while(wave()){
            auto old=volume;w.rounds++;w.visited+=list.size();w.deep=std::max(w.deep,last);
            assert(last<10000);
            for(u x:sources)if(auto c=unpaid(x)){
                u f=send(x,c);row[x].feed+=f;volume+=f;
            }
            assert(volume>old);
        }
        w.visited+=list.size();w.removed=list.size();w.count=full-w.removed;
        w.cost=volume;
        // Cut capacity computed by the caller with only its original
        // arrays. Save the smallest removal set for nesting checks.
        for(u x:retained)assert(row[x].depth);
        retained=list;
        return w;
    }
    void verify(const Widths&w,u h,const Bytes&l,const V<u>&psi,Audit&v)const{
        u value=0,used=0,cuts=0,mass=0;
        auto shared=[&](u x){return w.budget[x]>h&&!row[x].depth;};
        for(u x=0;x<n;x++){
            auto&r=row[x];bool allows=x>=a&&w.budget[x]>h;
            bool chosen=shared(x);
            if(chosen){
                mass++;assert(x<a||shared(psi[x]));
            }else assert(x>=a);
            bool left=x>a&&l[x]==l[x-1],right=x>=a&&x+1<n&&l[x]==l[x+1];
            cuts+=left&&chosen!=shared(x-1);
            if(!allows){
                assert(!r.fall&&!r.feed&&!r.used&&!r.side);continue;
            }
            u budget=(left&&w.budget[x-1]<=h)+(right&&w.budget[x+1]<=h);
            assert(r.feed<=price*budget&&r.used<=unit);
            if(r.child!=nil)assert(psi[r.child]==x&&r.child>=a&&w.budget[r.child]>h);
            else assert(!r.fall);
            assert(std::abs(r.side)<=int(price));
            if(!right||w.budget[x+1]<=h)assert(!r.side);
            int net=int(r.feed)-int(r.fall)-int(r.used)-r.side+row[x-1].side;
            if(psi[x]>=a)net+=int(row[psi[x]].fall);
            assert(!net);
            value+=r.feed;used+=r.used;
        }
        assert(mass==v.count&&value==used&&value==v.cost&&v.cost==unit*v.removed+price*cuts);
        v.cuts=cuts;
    }
};
using Dual=ScaledDual<1>;
}
