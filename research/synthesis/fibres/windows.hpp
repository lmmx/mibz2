#pragma once
#include "undo.hpp"
#include <cmath>
namespace fibre {
struct Move {
    int i,r,w;
};
struct Tape {
    int leading=0;
    vector<Move> items;
    explicit Tape(const Block& b){
        int z=1;
        for(int i=0;i<int(b.code.size())-1;i++){
            int s=b.code[i];
            if(s>=2){items.push_back({i,s-1,1});z=1;}
            else{
                auto& amt=items.empty()?leading:items.back().w;
                amt+=z*(s+1);
                z*=2;
            }
        }
    }
    template<class F>void walk(const Block& b,int win,bool same_length,F fn)const{
        assert(win>0&&win<=W);
        for(int i=0,j;i<int(items.size());i=j){
            Record v;int r[W];
            int next=(items[i].i/win+1)*win;
            for(j=i;j<int(items.size())&&items[j].i<next;j++){
                auto [p,x,w]=items[j];
                auto& t=b.trees[b.which[p/50]];
                r[v.n]=x;
                v.push(Slot(w,same_length?t.lengths.data()+1:nullptr,t.lengths[x+1],b.alpha.size()));
            }
            fn(i,v,r);
        }
    }
};
struct Metrics {
    Cost q;
    uint64_t frames=0,degree=0,single=0,worst=0,choices=0,mask=0,frozen=0,touched=0,
        unmoved=0,marks=0,names=0,cur=0,unstable=0,queries=0,affected=0,
        multi=0,pair=0,two=0,rank=0,ok=0;
    long double info=0;
    static const char* header(){
        return "tiles,moves,names,single,choices,largest,bits,unresolved_rank,unresolved_name,unresolved_link,unresolved_rows,two_worlds,swap,several,others,nodes,dead,branches,fresh,fresh_bad,success";
    }
    void show(std::ostream& o)const{
        o<<frames<<","<<degree<<","<<touched<<","<<single<<","<<choices<<","<<worst<<","<<double(info)<<","
         <<rank<<","<<names<<","<<unstable<<","<<affected<<","<<two<<","<<pair<<","<<multi<<","<<cur<<","
         <<q.nodes<<","<<q.dead<<","<<q.branches<<","<<q.fresh<<","<<q.fresh_bad<<","<<q.success;
    }
    void add(const Record& v,const Action& a,uint64_t count,const Agree* m){
        frames++;degree+=v.n;single+=count==1;
        touched+=a.d;choices+=count;worst=std::max(worst,count);
        info+=std::log2((long double)count);
        two+=count==2;multi+=count>2;
        int k=0;
        for(int j=0;j<v.n;j++){
            assert(m[j].a!=Agree::missing);
            rank+=m[j].r<0;
            names+=m[j].a<0;
            if(!m[j].stable()){
                affected+=v.slots[j].width;unstable++;k++;
            }
        }
        assert((count==1)==(k==0));
        if(count==2){
            if(k==2)pair++;else cur++;
        }
    }
};
}
