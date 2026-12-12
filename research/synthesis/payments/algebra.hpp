#pragma once
#include "../diagonal/test.hpp"
#include <map>
#include <set>
#include <array>
#include <cstdint>
namespace paid {
using namespace diag;
using std::min;
using std::max;
using Z=int64_t;
using Term=vector<int>;
struct Poly{
    Z v=0;
    std::map<Term,Z> e;
    void add(Term t,Z a){
        if(!a)return;
        if(t.empty()){v+=a;return;}
        auto [i,b]=e.try_emplace(std::move(t),0);
        i->second+=a;
        if(!i->second)e.erase(i);
    }
    void sum(const Poly& r,Z a=1,int x=-1){
        if(!a)return;
        if(x<0)v+=a*r.v;else add({x},a*r.v);
        for(auto& w:r.e){
            Term t=w.first;
            if(x>=0){
                auto j=std::lower_bound(t.begin(),t.end(),x);
                if(j==t.end()||*j!=x)t.insert(j,x);
            }
            add(std::move(t),w.second*a);
        }
    }
    void times(const Poly& r,const Poly& s){
        sum(r,s.v);sum(s,r.v);v-=r.v*s.v;
        for(auto& i:r.e)for(auto& j:s.e){
            Term t;std::set_union(i.first.begin(),i.first.end(),j.first.begin(),j.first.end(),std::back_inserter(t));
            add(std::move(t),i.second*j.second);
        }
    }
    Z eval(const Bytes& t)const{
        Z value=v;
        for(auto& i:e){
            bool bit=true;
            for(int x:i.first)bit&=t.at(x)>0;
            if(bit)value+=i.second;
        }
        return value;
    }
    bool empty()const{return v==0&&e.empty();}
    std::set<int> vars()const{
        std::set<int> y;
        for(auto& i:e)y.insert(i.first.begin(),i.first.end());
        return y;
    }
    int degree()const{
        int y=0;for(auto& i:e)y=max(y,int(i.first.size()));return y;
    }
    Z envelope()const{
        Z y=v;
        for(auto& i:e)y+=max(Z(0),i.second);
        return y;
    }
};
struct Part {int l,r,b0,b1,f,w,bit;};
struct Reads {Z look=0,rows=0,forks=0;};
struct Source{
    int n,p;
    Cuts c;
    vector<int> letters;
    std::array<vector<Part>,256> q;
    mutable Reads read{};
    // Each part calls itself exactly once per letter. No true
    // orientation in these arrays, including absolute offsets.
    explicit Source(const Column& t,bool equal,bool strict,Bytes& truth,bool protect=false):n(t.n),p(t.primary),c(counts(t)){
        truth.clear();auto x=t.runs;
        int m=x.size();
        auto put=[&](Run u){
            q[u.symbol].push_back({u.source,u.source+u.len,u.source,u.source,u.dest,u.len,-1});
        };
        for(int i=0;i<m;i+=2){
            auto a=x[i];
            if(i+1>=m){put(a);break;}
            auto b=x[i+1];bool open=!equal||a.len==b.len;
            // Use both unordered neighbour sets, even if one is
            // actually known. The criterion reveals no orientation.
            if(strict)for(int j:{i-2,i-1,i+2,i+3})if(0<=j&&j<m)
                open&=x[j].symbol!=a.symbol&&x[j].symbol!=b.symbol;
            if(protect&&n>1){
                assert(a.dest!=a.source&&b.dest!=b.source);
                open&=(a.dest!=a.source+b.len&&b.dest!=a.source);
            }
            if(!open){put(a);put(b);continue;}
            int v=truth.size(),l=a.source,r=b.source+b.len;
            truth.push_back(a.symbol>b.symbol);
            if(a.symbol>b.symbol)std::swap(a,b);
            assert(a.symbol<b.symbol);
            q[a.symbol].push_back({l,r,l,l+b.len,a.dest,a.len,v});
            q[b.symbol].push_back({l,r,l+a.len,l,b.dest,b.len,v});
        }
        for(int a=0;a<256;a++)if(c[a+1]>c[a])letters.push_back(a);
    }
    struct Query{int l,h,bit;};
    Query get(int a,int x) const{
        ++read.look;
        auto& w=q[a];
        int l=0,h=w.size();
        while(l<h){int m=(l+h)/2;++read.rows;if(w[m].r<=x)l=m+1;else h=m;}
        if(l==int(w.size()))return {c[a+1],c[a+1],-1};
        auto p=w[l];
        int y=p.f+std::clamp(x-p.b0,0,p.w),z=p.f+std::clamp(x-p.b1,0,p.w);
        return {y,z,y==z?-1:p.bit};
    }
    // Pull back x through h letters b then k letters a. At the
    // terminal evaluate the cut itself or a comparison with p.
    Poly call(int x,int a,int k,int b=-1,int h=0,bool compare=false)const{
        while(k>0||h>0){
            int f;
            if(h>0){f=b;--h;}else{f=a;--k;}
            auto t=get(f,x);
            if(t.bit>=0){
                ++read.forks;
                auto v=call(t.l,a,k,b,h,compare),w=call(t.h,a,k,b,h,compare);
                w.sum(v,-1);v.sum(w,1,t.bit);return v;
            }
            x=t.l;
        }
        Poly q;q.v=compare?x<=p:x;return q;
    }
    Poly window(int l,int r,int a,int k,int b=-1,int h=0)const{
        auto v=call(r,a,k,b,h);
        v.sum(call(l,a,k,b,h),-1);
        return v;
    }
};
struct Pay {
    Poly number,delta,reserve,overlap,seam;
    void add(const Poly& q,int b){
        number.sum(q);delta.sum(q,b-1);reserve.sum(q,max(b-1,0));
    }
    void hazards(const Source& x,int a,const vector<int>& live){
        overlap.sum(x.window(0,x.n,a,5));
        for(int b:live)if(b!=a)overlap.sum(x.window(0,x.n,a,4,b,4));
        seam.sum(x.window(x.p,x.p+1,a,4));
        for(int j=1;j<4;j++){
            auto after=x.call(0,a,4-j,-1,0,true);
            after.sum(x.call(x.n,a,4-j,-1,0,true),-1);
            auto before=x.window(x.p,x.p+1,a,j);
            seam.times(before,after);
        }
    }
};
struct Results {
    Z live=0,vars=0,cells=0,change=0,hits=0,fixed=0;
    Pay pay;
    std::set<int> all;
    template<class Fn> void compute(const Source& x,const Bytes& t,Fn check){
        vector<int> q;
        for(int a:x.letters)if(!x.window(0,x.n,a,4).empty())q.push_back(a);
        live=q.size();vars=t.size();
        for(int a:q){
            Poly first=x.call(0,a,4);
            for(int b:x.letters){
                auto next=x.call(x.c[b+1],a,4);
                Poly v=next;v.sum(first,-1);first=std::move(next);
                if(!v.empty())++cells;
                auto w=v.vars();
                all.insert(w.begin(),w.end());
                pay.add(v,b);
                check(a,b,v);
                if(!v.e.empty())++change;
                Z y=v.eval(t);hits+=y;
                if(v.e.empty())fixed+=y;
            }
            pay.hazards(x,a,q);
        }
        assert(hits==pay.number.eval(t));
    }
};
}
