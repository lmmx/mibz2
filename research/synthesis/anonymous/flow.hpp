#pragma once
#include "tape.hpp"
namespace anonq {
struct Arc {
    int x,w,target;
    const uint16_t *q;
    int id,a;
    int next(int i)const{return target+q[i];}
};
// P maps a source in the L holes through zero or more heavy steps,
// then a single thin step to the next L hole. Every arc has one word,
// a contiguous domain and increasing, generally noncontiguous image.
struct Flow {
    int n,m,root;
    Spine s;
    vector<Arc> e;
    vector<int> order;
    bool valid=false;
    Flow(const Layout& l,Sizes& b):n(l.n),m(l.m),root(l.root) {
        if(!s.build(l.g))return;
        int v=s.head,k=0,area=0;
        b.joins=s.steps;
        for(int a=0;a<256;a++){
            for(auto& frag:l.queue[a]){
                int f=0;
                while(f<int(frag.q.size())){
                    if(v<0)return;
                    auto t=s.nodes[v];
                    int w=std::min(t.w-k,int(frag.q.size())-f);
                    int x=t.prev[1]+k;
                    assert(w>0);
                    e.push_back({x,w,frag.base,frag.q.data()+f,t.id,a});
                    int size=1+s.rules[t.id].len;
                    if(size>(n-area)/w)return;
                    area+=w*size;k+=w;f+=w;
                    ++b.arcs;b.units+=w==1;
                    if(k==t.w){v=t.next[0];k=0;}else ++b.clips;
                }
            }
        }
        if(area!=n||v>=0)return;
        // Diagnostic adapter for a direct evaluator. Only the index of
        // arcs is sorted. There is no expanded point permutation.
        order.resize(e.size());std::iota(order.begin(),order.end(),0);
        std::sort(order.begin(),order.end(),[&](int i,int j){return e[i].x<e[j].x;});
        int h=0;
        for(int id:order){assert(e[id].x==h);h+=e[id].w;}
        valid=h==m;
    }
    const Arc& locate(int x)const{
        auto i=std::upper_bound(order.begin(),order.end(),x,[&](int a,int j){return a<e[j].x;});
        return e[*--i];
    }
    template<class F> void expand(const Arc& h,vector<int>& st,F add)const {
        if(h.id)st.push_back(h.id);
        while(!st.empty()) {
            int x=st.back();st.pop_back();
            if(x<=256)add(x-1);
            else{auto t=s.rules[x];st.push_back(t.r);st.push_back(t.l);}
        }
        add(h.a);
    }
    // This intentionally slow independent consumer uses the original
    // run decoder on final words. It tests the port object itself.
    template<class Step> bool write(Bytes& y,Step step)const {
        if(!valid)return false;
        int x=root,k=0,last=-1,seen=0;
        vector<int> stack;
        auto add=[&](int a) {
            ++seen;
            if(k==4){y.insert(y.end(),a,Byte(last));k=0;last=-1;}
            else {k=a==last?k+1:1;last=a;y.push_back(Byte(a));}
        };
        for(int j=0;j<m;j++){
            if(j&&x==root)return false;
            auto p=step(x);
            expand(e[p.first],stack,add);
            x=p.second;
        }
        return k!=4&&seen==n&&x==root;
    }
    bool write(Bytes& y)const{
        return write(y,[&](int x){
            const auto& p=locate(x);
            return std::make_pair(int(&p-e.data()),p.next(x-p.x));
        });
    }
};
}
