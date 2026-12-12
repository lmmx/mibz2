#pragma once
#include <cstring>
#include "../diagonal/test.hpp"
namespace adjacent {
using namespace diag;
using U=uint32_t;
using H=uint16_t;
struct Band {int end,source,code;};
struct Data{
    int n,p,m,mark;
    vector<Band> bands;
    vector<Bytes> dict;
    Bytes letters;
    static Data load(const std::string& dir,U key){
        auto b=file(dir+"/"+std::to_string(key)+".bands");
        size_t k=0;
        auto get=[&](){U x=0;std::memcpy(&x,&b.at(k),4);k+=4;return int(x);};
        Data d{};d.n=get();d.p=get();d.m=get();d.mark=get();
        int nb=get(),nc=get();
        for(int i=0;i<nb;i++)d.bands.push_back({get(),get(),get()});
        for(int i=0;i<nc;i++){
            int n=get();
            d.dict.emplace_back(b.begin()+k,b.begin()+k+n);
            k+=n;
        }
        assert(k+d.m==b.size());d.letters.assign(b.begin()+k,b.end());
        return d;
    }
};
struct Colour {
    int r,h;
    int operator()(int i)const{return i/h%r;}
    int right(int i)const{return (i/h+1)*h;}
};
struct Group {int n,a,p;};
using Tallies=vector<Group>;
inline Tallies count(const Bytes&s,Colour f){
    // Representative acquisition. For a group one only needs a number
    // at its end. Do not save the positions.
    std::array<Tallies,256> heaps;
    std::array<int,256> c{};
    int n=s.size();
    for(int i=0;i<n;){
        int p=f(i),k=std::min(f.right(i),n);
        for(;i<k;i++)++c[s[i]];
        for(int a=0;a<256;a++)if(c[a]){
            heaps[a].push_back({c[a],a,p});c[a]=0;
        }
    }
    Tallies u;
    for(auto&v:heaps)u.insert(u.end(),v.begin(),v.end());
    return u;
}
struct Part {int t,s,n,a,p,q,w;};
struct AtlasPlan {
    int R,D,n;
    vector<Part> u;
    vector<int> hist;
    vector<int> need;
    int nodes=0,valid=0;
    int id(int q,int w) const{return D*q+w;}
    int key(const Part&o)const{return R*id(o.q,o.w)+o.p;}
    void build(Colour f,const Tallies&groups,const vector<Band>&bands,int dict){
        R=f.r;D=dict;n=0;u.clear();
        hist.assign(R*R*D,0);need.assign(R*D,0);
        int g=0,rem=groups[g].n;
        for(Band b:bands){
            int s=b.source;
            while(n<b.end){
                int k=std::min({b.end-n,rem,f.right(s)-s});
                int q=f(s);
                assert(k>0);
                auto &a=groups[g];
                Part t{n,s,k,a.a,a.p,q,b.code};
                u.push_back(t);
                hist[key(t)]+=k;
                n+=k;s+=k;rem-=k;
                if(!rem&&++g<int(groups.size()))rem=groups[g].n;
            }
        }
        assert(g==int(groups.size()));
        nodes=valid=0;
        for(int i=0;i<R*D;i++){
            for(int z=0;z<R;z++){
                int a=hist[i*R+z];
                need[i]=std::max(need[i],a);
                nodes+=(a>0);
            }
            valid+=need[i]>0;
        }
    }
    // Required low names per phase for dictionary granularity g.
    vector<int> price(int g) const{
        vector<int> cost(R);
        for(int i=0;i<R*D;i++)cost[i/D]+=(need[i]+g-1)/g*g;
        return cost;
    }
};
inline U key(const std::string& root,int i){
    std::ifstream in(stem(root,i)+".coded",std::ios::binary);
    in.seekg(10);U v=0;
    for(int j=0;j<4;j++)v=v*256+in.get();
    return v;
}
} // namespace adjacent
