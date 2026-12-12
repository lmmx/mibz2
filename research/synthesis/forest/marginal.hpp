#pragma once
#include "forest.hpp"
namespace grove {
// Projection of a consecutive window by the number of choices
// of each immediate subtree. Order is discarded inside this query.
struct Batches {
    const Router& t;
    vector<int> i,u,total,next;
    int sigma;
    int calls=0,queries=0,visits=0,groups=0,partials=0,forks=0,cut=0;
    explicit Batches(const Router& t,int s):t(t),u(t.v.size()),total(t.v.size()+s),next(total.size()),sigma(s){
        for(auto a:t.v)i.push_back(a.first);
    }
    template<class Consume> void pull(int w,Consume emit){
        ++queries;
        // A work list suffices because each child has a unique parent,
        // and every parent flushes at most once per request.
        int head=t.root+sigma;
        next[head]=-1;total[head]=w;
        while(head>=0){
            int j=head-sigma;
            int k=total[head];total[head]=0;
            head=next[head];
            if(j<0){++groups;emit(~j,k);continue;}
            ++calls;
            int d=0;
            while(k){
                auto r=t.e.at(i[j]);int a=r.a+sigma;
                ++visits;int v=std::min(k,r.w-u[j]);
                if((u[j]+=v)==r.w){++i[j];u[j]=0;}else ++partials;
                if(total[a]==0){next[a]=head;head=a;++d;}
                total[a]+=v;k-=v;
            }
            forks+=d>1;cut+=d==1;
        }
    }
    void check()const{for(int j=0;j<int(t.v.size());j++)assert(!u[j]&&i[j]==t.v[j].last);}
};
}
