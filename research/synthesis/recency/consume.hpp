#pragma once
#include "action.hpp"
namespace session {
struct Delivery {
    struct Move {int k,a,y;};
    Bytes result;
    int joins=0,patches=0,visits=0;
    // Control for the handoff. It buys the usual heavy contraction,
    // explicit thin links and the full lap in addition to the new front.
    bool run(const Ledger& h){
        Spine s;if(!s.build(h.g))return false;
        joins=s.steps;
        vector<Move> edges(h.m);
        int v=s.head,k=0,area=0,filled=0;
        for(int a=0;a<256;a++){
            for(int i=h.heads[a];i>=0;i=h.pages[i].next){
                auto& p=h.pages[i];
                for(int r=0;r<p.len;){
                    if(v<0)return false;
                    auto z=s.nodes[v];int w=std::min(p.len-r,z.w-k);
                    if(w<=0)return false;
                    int x=z.prev[1]+k;
                    for(int j=0;j<w;j++)edges[x+j]={z.id,a,p.base+p.loc[r+j]};
                    int len=1+s.rules[z.id].len;
                    if(w>(h.n-area)/len)return false;
                    area+=w*len;k+=w;r+=w;filled+=w;
                    if(k==z.w){v=z.next[0];k=0;}
                }
            }
        }
        if(area!=h.n||v>=0||filled!=h.m)return false;
        int x=h.root,last=-1,n=0,seen=0;
        auto put=[&](int a){
            ++seen;
            if(n==4){result.insert(result.end(),a,Byte(last));n=0;last=-1;++patches;}
            else{n=last==a?n+1:1;last=a;result.push_back(a);}
        };
        vector<int> st;
        for(;visits<h.m;visits++){
            if(visits&&x==h.root)return false;
            auto w=edges[x];x=w.y;
            if(w.k)st.push_back(w.k);
            while(!st.empty()){
                int q=st.back();st.pop_back();
                if(q<=256)put(q-1);
                else{auto r=s.rules[q];st.push_back(r.r);st.push_back(r.l);}
            }
            put(w.a);
        }
        return seen==h.n&&n!=4&&x==h.root;
    }
};
}
