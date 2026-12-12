#pragma once
#include "../diagonal/test.hpp"
#include <array>
#include <cstdint>
namespace tally {
using namespace diag;
using std::min;
using std::max;
using Price=int64_t;
struct Range{int l,h;};
struct Value{
    Price delta=0,edits=0,fault=0;
    Value& operator+=(Value x){
        delta+=x.delta;edits+=x.edits;fault+=x.fault;return *this;
    }
    Value operator*(Price k)const{return {delta*k,edits*k,fault*k};}
    bool operator==(Value x)const{return delta==x.delta&&edits==x.edits&&fault==x.fault;}
};
struct Bill {
    Price cuts=0,cert=0,prune=0,targets=0,products=0,split=0,passes=0,
      hits=0,chunks=0,mass=0,links=0,valid=0,regions=0;
};
struct Element {Range r;int tag;Value w;};
struct Step {
    Value v;
    int unknown;
    bool operator==(Step t)const{return v==t.v&&unknown==t.unknown;}
};
struct Group {Range r; Step val;};
using Partition=std::array<vector<Group>,256>;
struct Event{int x;Value v;int du;};
template<class Index> struct Reader {
    Index& data;
    const Cuts& c;
    int p,n,pc;
    bool lazy;
    Bill b;
    vector<int> letters;
    std::array<vector<Element>,256> sec;
    Partition value;
    explicit Reader(Index& t,bool use):data(t),c(t.c),p(t.p),n(t.n),
        pc(int(std::upper_bound(c.begin(),c.end(),p)-c.begin())-1),lazy(use) {
        for(int a=0;a<256;a++)if(c[a+1]>c[a])letters.push_back(a);
    }
    // G^d(x), using inventory envelopes where permitted.
    Range power(int a,int d,int x,bool exact) {
        Range t{x,x};
        while(d--){
            auto lo=data.rank(a,t.l,exact);
            auto hi=t.l==t.h?lo:data.rank(a,t.h,exact);
            t={c[a]+lo.l,c[a]+hi.h};
        }
        return t;
    }
    static int clamp(int x,Range q){return min(q.h,max(q.l,x));}
    int finish(int a,int d,int x,Range target,Range bounds){
        ++b.cuts;
        int l=clamp(bounds.l,target),h=clamp(bounds.h,target);
        if(l==h){++b.cert;return l;}
        auto t=power(a,d,x,true);
        assert(t.l==t.h&&l<=clamp(t.l,target)&&clamp(t.h,target)<=h);
        return clamp(t.l,target);
    }
    int cut(int a,int d,int x,Range target){
        if(!lazy){++b.cuts;return clamp(power(a,d,x,true).l,target);}
        return finish(a,d,x,target,power(a,d,x,false));
    }
    // Pull [x,y) back d equal letters and restrict to the given domain.
    Range back(int a,int d,Range q,Range target){
        ++b.products;
        if(lazy){
            auto l=power(a,d,q.l,false),h=power(a,d,q.h,false);
            if(max(l.l,target.l)>=min(h.h,target.h)){++b.prune;return {0,0};}
            return {finish(a,d,q.l,target,l),finish(a,d,q.h,target,h)};
        }
        return {cut(a,d,q.l,target),cut(a,d,q.h,target)};
    }
    // Split a quartet interval by the letter *after* the quartet.
    // This is the only alphabet search needed for its weight.
    void distribute(int a,Range t,int l,int r,const vector<int>& invalid,int final){
        if(t.l>=t.h)return;
        if(l+1<r){
            int u=(l+r)/2;
            int x=cut(a,4,c[letters[u]],t);++b.split;
            distribute(a,{t.l,x},l,u,invalid,final);
            distribute(a,{x,t.h},u,r,invalid,final);
            return;
        }
        int k=letters[l],x=t.l;
        auto emit=[&](int y){
            if(x<y){
                sec[a].push_back({{x,y},k,{k-1,1,0}});
                b.valid+=y-x;
            }
        };
        for(int y:invalid)if(y>=t.l&&y<t.h){
            emit(y);
            if(y==final){sec[a].push_back({{y,y+1},-1,{0,0,1}});++b.valid;}
            x=y+1;
        }
        emit(t.h);
    }
    void starts(){
        for(int a:letters){
            Range q{c[a],c[a+1]};
            auto t=back(a,3,q,q);
            if(t.l>=t.h)continue;
            ++b.regions;b.hits+=t.h-t.l;
            vector<int> bad;int final=-1;
            for(int j=a==pc?1:4;j<=4;j++){
                auto y=back(a,j,{p,p+1},t);
                if(y.l<y.h){
                    assert(y.l+1==y.h);
                    bad.push_back(y.l);
                    if(j==4)final=y.l;
                }
            }
            std::sort(bad.begin(),bad.end());
            distribute(a,t,0,int(letters.size()),bad,final);
            b.chunks+=sec[a].size();
            for(auto v:sec[a])value[a].push_back({v.r,{{},1}});
        }
    }
    // Solve the adjoint triangular system on constant intervals.
    // Terminal candidates have no successor through the primary.
    void project(int a,const Element& r,vector<Group>& out) {
        ++b.targets;
        vector<Event> events;
        auto append=[&](int l,int h,Step z){
            if(h<=l)return;
            b.mass+=h-l;
            if(!out.empty()&&out.back().r.h==l&&out.back().val==z)out.back().r.h=h;
            else out.push_back({{l,h},z});
        };
        if(r.tag>=0){
            for(int d=a==r.tag?1:4;d<=4;d++){
                for(auto v:value[d==4?r.tag:a]){
                    // The current element excludes all starts whose fourth
                    // successor is p, and has no p in its first 3 successors.
                    auto y=back(a,d,v.r,r.r);
                    if(y.l>=y.h)continue;
                    ++b.links;
                    events.push_back({y.l,v.val.v*(-1),v.val.unknown});
                    events.push_back({y.h,v.val.v,-v.val.unknown});
                }
            }
        }
        std::sort(events.begin(),events.end(),[](auto x,auto y){return x.x<y.x;});
        int x=r.r.l,wait=0;
        auto w=r.w;
        auto add=[&](int y){
            if(wait)append(x,y,{{},1});
            else append(x,y,{w,0});
            x=y;
        };
        for(auto e:events){add(e.x);w+=e.v;wait+=e.du;}
        add(r.r.h);
        assert(wait==0&&w==r.w);
    }
    Value solve(){
        if(n<4)return {n,0,0};
        starts();
        for(;;){
            Partition next;
            bool open=false;
            ++b.passes;assert(b.passes<=n+1);
            Value answer{n,0,0};
            for(int a:letters)if(!sec[a].empty()){
                for(auto r:sec[a])project(a,r,next[a]);
                for(auto g:next[a]){
                    open|=bool(g.val.unknown);
                    answer+=g.val.v*(g.r.h-g.r.l);
                }
            }
            value.swap(next);
            if(!open)return answer;
        }
    }
};
}
