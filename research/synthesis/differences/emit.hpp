#pragma once
#include "recipe.hpp"

namespace crossing {
struct Copy { int dest,src,n; };
struct Ready {
    vector<uint64_t> map;
    explicit Ready(int n):map((n+63)/64){}
    // Every range passed to put is known disjoint from earlier ranges.
    void put(int i,int n) {
        while(n){
            int l=i&63,h=std::min(n,64-l);
            auto bits=(~uint64_t(0)>>(64-h))<<l;
            auto& w=map[i>>6];assert(!(bits&w));w|=bits;
            n-=h;i+=h;
        }
    }
    int span(int i,int n,Stats& s)const{
        bool known=(map[i>>6]>>(i&63))&1;
        int k=0;
        while(k<n){
            ++s.probes;
            int l=(i+k)&63,d=std::min(n-k,64-l);
            auto x=(map[(i+k)>>6]^(known?~uint64_t(0):0))>>l;
            if(x){int h=__builtin_ctzll(x);if(h<d){k+=h;break;}}
            k+=d;
        }
        assert(k>0);
        return known?k:-k;
    }
};
inline bool evaluate(vector<Item>& v,int root,int n,int decoded,Bytes& out,Stats& s) {
    int k=v.size(),j=root,total=0,rows=0;
    for(int i=0;i<k;i++){
        if(j<0 || (i&&j==root))return false;
        auto& t=v[j];
        if(t.next<0)return false;
        t.offset=total;
        total+=t.width+v[t.next].height;rows+=t.width+1;
        j=t.next;
    }
    if(j!=root || rows!=n || total!=decoded)return false;
    out.resize(total);
    Ready ok(total);
    vector<Copy> todo,later;
    for(int i=0;i<k;i++){
        auto& t=v[i];
        auto& f=v[t.next];
        if(f.height) {
            int pos=t.offset+t.width;
            std::memset(out.data()+pos,f.label,f.height);
            ok.put(pos,f.height);
        }
        if(t.width){
            if(t.donor<0)return false;
            int at=v[t.donor].offset+t.add;
            if(at<0||at+t.width>total)return false;
            todo.push_back({t.offset,at,t.width});
            s.copied+=t.width;s.maxspan=std::max(s.maxspan,t.width);
        }
    }
    s.copies=todo.size();
    int done=0;
    while(!todo.empty()){
        ++s.waves;
        s.peak=std::max(s.peak,int(todo.size()));
        int last=done;later.clear();
        for(auto c:todo){
            s.scanned+=c.n;
            while(c.n){
                ++s.tests;
                int len=ok.span(c.src,c.n,s),h=std::abs(len);
                if(len<0)later.push_back({c.dest,c.src,h});
                else {
                    assert(c.src+h<=c.dest || c.dest+h<=c.src);
                    std::memcpy(out.data()+c.dest,out.data()+c.src,h);
                    ok.put(c.dest,h);done+=h;++s.pieces;
                }
                c.src+=h;c.dest+=h;c.n-=h;
            }
        }
        if(last==done)return false;
        std::swap(later,todo);
    }
    return done==s.copied;
}
template<bool extreme=false> inline bool solve(const Column& c,bool change,Bytes& out,Stats& s) {
    auto plan=project(c,counts(c));
    if(plan.unfinished)return false;
    vector<Item> items;
    {
        Segments g(c,plan,change,s);
        Transport<extreme> trace(s);
        if(!trace.run(g))return false;
        items=std::move(trace.items);
    }
    return evaluate(items,s.root,c.n,plan.output,out,s);
}
}
