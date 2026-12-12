#pragma once
#include "source.hpp"
namespace codeword {
struct Offer { int lo; bool unique; };
struct Erasure {
    // live recent handles are oldest-first as on the original code line
    vector<int> recent, residual, kept, prev;
    Erasure(int sigma,int n):prev(n,-1-sigma){
        for(int j=-sigma;j<0;j++)recent.push_back(j);
    }
    void put(int i,Offer a) {
        int n=recent.size();
        if(a.unique&&a.lo<n){
            prev[i]=recent[n-1-a.lo];
            recent.erase(recent.end()-1-a.lo);
        }else {
            kept.push_back(i);
            if(a.lo<n){
                residual.insert(residual.end(),recent.begin(),recent.end()-a.lo);
                recent.erase(recent.begin(),recent.end()-a.lo);
            }
        }
        recent.push_back(i);
    }
    void close() {residual.insert(residual.end(),recent.begin(),recent.end());}
    // Residual digits still count from the oldest end, even at a gap.
    vector<int> complete(const vector<int>& r,int sigma) const {
        auto out=prev,v=residual;
        int k=0;
        for(int j:kept) {
            int h=sigma-1-r[j];
            assert(0<=h&&h<sigma);
            out[j]=v.at(k+h);
            for(int y=h;y>0;y--)v[k+y]=v[k+y-1];
            ++k;
        }
        out.insert(out.end(),v.begin()+k,v.end());
        return out;
    }
};
inline vector<int> direct(const vector<int>& a,int sigma){
    vector<int> u(sigma),out;
    std::iota(u.begin(),u.end(),-sigma);
    int j=0;
    for(int r:a) {
        auto pos=u.end()-1-r;
        out.push_back(*pos);
        u.erase(pos);u.push_back(j++);
    }
    out.insert(out.end(),u.begin(),u.end());
    return out;
}
}
