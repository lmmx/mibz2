#pragma once
#include "emit.hpp"
namespace crossing {
struct Requests {
    int main=0, nested=0, peak=0, bytes=0, both=0, directory=0;
    long long extra=0,checks=0,edges=0;
};
struct Need {
    int x,lo,hi,cursor;
    bool whole;
};
struct Span {
    int lo,hi,dx,state=0;
};
// Make the command list in payload order in one tour over the *heads*.
// Positions for the extreme witness use that same tour. Revisit nonempty
// commands once to substitute the final offsets.
inline bool demand(vector<Item>& v,int root,int n,int decoded,Bytes& out,Requests& s) {
    int k=v.size(),j=root,total=0,rows=0;
    vector<Span> q;
    out.resize(decoded);
    for(int i=0;i<k;i++){
        if(j<0||(i&&j==root))return false;
        auto& t=v[j];
        if(t.next<0)return false;
        t.offset=total;
        if(t.width)q.push_back({total,total+t.width,j});
        total+=t.width;rows+=t.width+1;
        auto& f=v[t.next];
        if(total+f.height>decoded)return false;
        if(f.height)std::memset(out.data()+total,f.label,f.height);
        total+=f.height;
        j=t.next;
    }
    if(j!=root||rows!=n||total!=decoded)return false;
    for(auto& e:q){
        auto& t=v[e.dx];
        if(t.donor<0)return false;
        e.dx=v[t.donor].offset+t.add-e.lo;
        if(!e.dx || e.lo+e.dx<0 || e.hi+e.dx>decoded)return false;
        s.bytes+=e.hi-e.lo;
    }
    int r=q.size();
    static constexpr int shift=6;
    vector<int> index;
    j=0;
    for(int i=0;i<decoded;i+=1<<shift){
        while(j<r&&q[j].hi<=i)++j;
        index.push_back(j);
    }
    s.directory=index.size();
    vector<Need> stack;
    auto enter=[&](int i,int l,int h){
        auto& e=q[i];bool full=!e.state;
        if(full){l=e.lo;h=e.hi;e.state=1;++s.main;}
        else{++s.nested;s.extra+=h-l;}
        int a=l+e.dx,u=index[a>>shift];
        while(u<r&&q[u].hi<=a){++u;++s.checks;}
        stack.push_back({i,l,h,u,full});
        s.peak=std::max(s.peak,int(stack.size()));
    };
    for(int z=0;z<r;z++)if(!q[z].state) {
        enter(z,q[z].lo,q[z].hi);
        while(!stack.empty()){
            auto& t=stack.back();
            auto& e=q[t.x];
            int a=t.lo+e.dx,b=t.hi+e.dx,i=t.cursor;
            if(i<r&&q[i].lo<b){
                ++t.cursor;++s.edges;
                if(q[i].state!=2)enter(i,std::max(a,q[i].lo),std::min(b,q[i].hi));
            } else {
                if(a<t.hi&&t.lo<b)++s.both;
                std::memmove(out.data()+t.lo,out.data()+a,t.hi-t.lo);
                if(t.whole)e.state=2;
                stack.pop_back();
            }
        }
    }
    return s.main==r;
}
template<bool extreme=true> inline bool direct(const Column& c,Bytes& out,Stats& s,Requests& req) {
    auto plan=project(c,counts(c));
    if(plan.unfinished)return false;
    vector<Item> items;
    {
        Segments g(c,plan,false,s);
        Transport<extreme> trace(s);
        if(!trace.run(g))return false;
        items=std::move(trace.items);
    }
    return demand(items,s.root,c.n,plan.output,out,req);
}
}
