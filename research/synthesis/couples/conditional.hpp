#pragma once
#include "geometry.hpp"
namespace adjacent {
struct Conditional {
    int r,g,width;
    vector<int> names;
    vector<int> label;
    vector<int> used;
    int phase(int x)const{return x/width;}
    int next(int prior,int low)const{return phase(prior&65535)*65536+low;}
    bool assign(const AtlasPlan&a,int granule){
        r=a.R;g=granule;width=65536/r;
        names.resize(a.u.size());
        label.assign(65536*r/g,-1);
        used.assign(r*r,0);
        vector<int> offset(a.hist.size(),0);
        for(int q=0;q<r;q++)for(int w=0;w<a.D;w++){
            int i=a.id(q,w)*r;
            for(int p=0;p<r;p++){
                int &n=used[p*r+q],h=(a.hist[i+p]+g-1)/g;
                int start=p*65536+q*width+n;
                if(n+h*g>width)return false;
                std::fill_n(label.begin()+start/g,h,w);
                offset[i+p]=start%65536;
                n+=h*g;
            }
        }
        size_t i=0;
        for(auto z:a.u){
            int &v=offset[a.key(z)];
            names[i++]=v;v+=z.n;
        }
        return true;
    }
    int decode(int x)const{return label[x/g];}
    int lines()const{
        int n=0;for(auto k:used)n+=(k+31)/32;
        return n;
    }
    int code_lines()const{
        int n=0;for(auto k:used)n+=(k/g+31)/32;
        return n;
    }
};
} // namespace adjacent
