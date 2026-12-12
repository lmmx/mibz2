#pragma once
#include "../selection/mesh.hpp"
namespace exposed {
using namespace selectq;
struct Weights {
    int step=4,header=8,perbyte=1;
    int price(int len)const{return len==1?0:header+perbyte*len;}
};
struct Outcome {
    vector<int> reach,extra;
    Price cost=0,n=0,tags=0,bank=0;
};
struct Issue {
    int width,span,d;
    vector<int> children;
};
struct Model {
    vector<Issue> a;
    Weights fee;
    int n;
    int size()const{return int(a.size());}
    explicit Model(const Mesh& m,Weights f={}):fee(f),n(m.n){
        for(auto& v:m.v)a.push_back({v.w,v.span,v.d,v.children});
    }
    Price gain(const Outcome& z,int i)const{
        return Price(fee.step)*z.reach[i]*z.extra[i]-fee.price(a[i].span);
    }
    Outcome apply(const Bytes& use)const{
        Outcome z;z.n=n;
        z.reach.reserve(size());z.extra.reserve(size());
        for(int i=0;i<size();i++){
            auto& v=a[i];
            int x=v.d;
            for(int j:v.children)if(!use[j])x+=z.extra[j];
            z.extra.push_back(x);
            z.reach.push_back(v.width);
            if(use[i]){
                // W counts the occurrences before any narrower
                // ancestors are applied. Descendants have been priced.
                z.n-=Price(x)*v.width;
                z.cost+=fee.price(v.span);
                if(v.span>1){++z.tags;z.bank+=v.span;}
            }
        }
        for(int i=size();i-->0;){
            int paid=a[i].width-(use[i]?0:z.reach[i]);
            for(int j:a[i].children)z.reach[j]-=paid;
        }
        z.cost+=z.n*fee.step;
        assert(z.n>=1);
        return z;
    }
};
struct Reduction {
    const Model& m;
    Bytes lo,hi;
    Outcome left,right;
    int rounds=0,selected=0,fixed=0,free=0,edges=0,skipped=0,large=0,pairs=0;
    vector<vector<int>> next,prior,groups;
    explicit Reduction(const Model& g):m(g),lo(g.size()),hi(g.size(),1),next(g.size()),prior(g.size()){}
    void settle(){
        for(;;){
            ++rounds;
            left=m.apply(lo);right=m.apply(hi);
            bool changed=false;
            for(int i=0;i<m.size();++i)if(!lo[i]&&hi[i]){
                auto l=m.gain(left,i),r=m.gain(right,i);
                assert(l>=r);
                if(l<=0)hi[i]=0,changed=true;
                else if(r>=0)lo[i]=1,changed=true;
            }
            if(!changed)break;
        }
        for(int i=0;i<m.size();i++){
            selected+=lo[i];fixed+=!hi[i];free+=lo[i]!=hi[i];
        }
    }
    // Bypass forced-off calls. The first free descendant stops the
    // expansion here, so repeated edges must keep their multiplicity.
    void add(int i,int j){
        if(lo[j])return;
        if(hi[j]){next[i].push_back(j);prior[j].push_back(i);++edges;return;}
        ++skipped;for(int k:m.a[j].children)add(i,k);
    }
    void split(){
        vector<Byte> seen(m.size());
        for(int i=0;i<m.size();++i)if(lo[i]!=hi[i])for(int j:m.a[i].children)add(i,j);
        for(int i=0;i<m.size();++i)if(lo[i]!=hi[i]&&!seen[i]){
            groups.push_back({i});seen[i]=1;
            auto& q=groups.back();
            auto visit=[&](int k){if(!seen[k]){seen[k]=1;q.push_back(k);}};
            for(int t=0;t<int(q.size());++t){
                int j=q[t];
                for(int k:next[j])visit(k);
                for(int k:prior[j])visit(k);
            }
            std::sort(q.begin(),q.end());
            large=std::max(large,int(q.size()));
            pairs+=q.size()==2;
        }
    }
};
}
