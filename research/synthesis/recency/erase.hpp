#pragma once
#include "local.hpp"
#include <algorithm>
namespace recency {
struct Rest {
    int m;
    vector<int> tok,col; // chronological handles and input, oldest first
};
struct Code {
    const Bytes& r;
    int sigma;
    vector<int> pred,tail;
    // Resulting permutation is pred followed by the σ unused handles
    // in oldest-first order. Initial slot j is represented by -1-j.
    Code(const Bytes& a,int s):r(a),sigma(s),pred(a.size(),-s-1){}
    Rest initial()const{
        Rest u{sigma,vector<int>(r.size()),vector<int>(sigma+r.size())};
        std::iota(u.tok.begin(),u.tok.end(),0);std::iota(u.col.begin(),u.col.end(),-sigma);return u;
    }
    // Sliding 64-handle aperture on a residual *order code*. All choices
    // are on the compact input. No alphabet or active recency list.
    Rest peel(const Rest& u,int w,int shift=0){
        int n=int(u.tok.size());
        assert(w<=64&&w>=1&&int(u.col.size())==u.m+n&&shift>=0&&shift<u.m);
        Rest v{u.m,{},{}};
        int m=u.m-shift;
        if(m>w)v.col.insert(v.col.end(),u.col.begin(),u.col.begin()+m-w);
        uint64_t mask=low(std::min(w,m)),all=low(w);
        for(int j=0;j<n;j++){
            int i=u.tok[j],x=r[i]-(sigma-m);
            assert(0<=x&&x<m);
            uint64_t b=x<w?_pdep_u64(uint64_t(1)<<x,mask):0;
            if(b){
                int p=m+j-1-__builtin_ctzll(b);
                assert(pred[i]<-sigma);
                pred[i]=u.col[p];
                mask^=b;
            }else v.tok.push_back(i);
            if(mask>>(w-1))v.col.push_back(u.col[m+j-w]);
            mask=((mask<<1)|1)&all;
        }
        for(int j=std::min(m+n,w)-1;j>=0;j--)if(mask&(uint64_t(1)<<j))v.col.push_back(u.col[m+n-1-j]);
        v.col.insert(v.col.end(),u.col.end()-shift,u.col.end());
        assert(int(v.col.size())==v.m+int(v.tok.size()));return v;
    }
    // Greedy split off every code digit below h. No lag bound.
    // The untouched end positions can be discarded at this level and
    // restored after evaluating the next smaller alphabet.
    Rest tier(const Rest& u,int h,vector<int>& suffix){
        assert(0<h&&h<=64&&h<=u.m);
        int n=u.tok.size(),k=u.m-h;
        Rest v{k,{},vector<int>(u.col.begin(),u.col.begin()+k)};
        vector<int> z;
        z.reserve(h);
        for(int i=u.m;i-->k;)z.push_back(u.col[i]);
        for(int j=0;j<n;j++){
            int i=u.tok[j],x=r[i]-(sigma-u.m);assert(0<=x&&x<u.m);
            int t=std::min(x,h-1);
            if(x<h)pred[i]=z[t];
            else{v.tok.push_back(i);v.col.push_back(z[t]);}
            for(;t;t--)z[t]=z[t-1];
            z[0]=u.col[u.m+j];
        }
        suffix.insert(suffix.end(),z.begin(),z.end());
        assert(int(v.col.size())==v.m+int(v.tok.size()));return v;
    }
    void check()const{
        vector<int> q(sigma);
        std::iota(q.begin(),q.end(),-sigma);
        for(int i=0;i<int(r.size());i++){
            int j=sigma-r[i]-1;
            assert(q[j]==pred[i]);q.erase(q.begin()+j);q.push_back(i);
        }
        assert(q==tail);
    }
    vector<int> round(int w,bool adapt){
        Rest u=initial();
        vector<int> next;
        while(!u.tok.empty()){
            int shift=0;
            if(adapt){shift=sigma;for(int i:u.tok)shift=std::min(shift,int(r[i]));}
            auto v=peel(u,w,shift);
            next.push_back(v.tok.size());
            if(u.tok.size()==v.tok.size()){
                assert(!adapt);break;
            }
            u=std::move(v);
        }
        if(u.tok.empty()){tail=u.col;check();}
        return next;
    }
    vector<int> layers(int h) {
        Rest u=initial();
        vector<int> p,fin;
        while(!u.tok.empty()){
            u=tier(u,std::min(h,u.m),fin);
            p.push_back(u.tok.size());
        }
        tail=u.col;
        tail.insert(tail.end(),fin.rbegin(),fin.rend());
        check();return p;
    }
};
}
