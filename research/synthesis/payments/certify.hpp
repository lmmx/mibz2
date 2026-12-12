#pragma once
#include "algebra.hpp"
namespace paid {
inline Poly centred(const Poly& p,const Bytes& t){
    Poly v;v.v=p.v;
    for(auto& a:p.e){
        auto& ids=a.first;
        auto rec=[&](auto&& rec,int d,Term& w,Z q)->void{
            if(d==int(ids.size())){v.add(w,q);return;}
            int b=ids[d];
            if(t[b])rec(rec,d+1,w,q);
            w.push_back(b);rec(rec,d+1,w,t[b]?-q:q);w.pop_back();
        };
        Term u;rec(rec,0,u,a.second);
    }
    assert(v.v==p.eval(t));return v;
}
using Control=std::set<int>;
struct Certificate{
    vector<Term> edges;
    Control possible,forced,best;
    Z calls=0;
    void add(const Poly& p,const Bytes& t){
        auto q=centred(p,t);
        assert(q.vars()==p.vars());
        for(auto& a:q.e){
            edges.push_back(a.first);
            for(int b:a.first)possible.insert(b);
            if(a.first.size()==1)forced.insert(a.first[0]);
        }
    }
    void search(Control& use){
        ++calls;
        if(use.size()>=best.size())return;
        const Term* need=nullptr;
        Control placed;
        int bound=0;
        for(auto& t:edges){
            bool hit=false,conflict=false;
            for(int id:t){hit|=use.count(id)>0;conflict|=placed.count(id)>0;}
            if(hit)continue;
            if(!need||t.size()<need->size())need=&t;
            if(!conflict){placed.insert(t.begin(),t.end());++bound;}
        }
        if(!need){best=use;return;}
        if(use.size()+bound>=best.size())return;
        for(int b:*need){
            use.insert(b);
            search(use);
            use.erase(b);
        }
    }
    void solve(){
        best=possible;Control u=forced;
        search(u);
        for(auto& t:edges)assert(std::any_of(t.begin(),t.end(),[&](int x){return best.count(x);}));
    }
};
inline Poly fix(const Poly& p,int i,int v) {
    Poly out;out.v=p.v;
    for(auto& w:p.e){
        Term t=w.first;
        auto j=std::lower_bound(t.begin(),t.end(),i);
        if(j!=t.end()&&*j==i){
            if(!v)continue;
            t.erase(j);
        }
        out.add(std::move(t),w.second);
    }
    return out;
}
// Consumer uses only the replies about bits it explicitly asks about.
struct Reading {
    Z rounds=0,inspected=0;
    template<class Ask> void solve(vector<Poly>& q,Ask ask){
        for(;;){
            std::map<int,int> weight;
            for(auto& v:q)for(auto& e:v.e)for(int i:e.first){weight[i]+=256/int(e.first.size());++inspected;}
            if(weight.empty())return;
            auto o=*std::max_element(weight.begin(),weight.end(),[](auto a,auto b){return a.second<b.second;});
            int bit=ask(o.first);
            ++rounds;
            for(auto& v:q)v=fix(v,o.first,bit);
        }
    }
};
}
