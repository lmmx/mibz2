#pragma once
#include <algorithm>
#include <array>
#include <vector>
#include <cstdint>
#include <cassert>
#include <limits>
#include <iostream>
#include <fstream>
#include <numeric>
namespace burst{
using u=uint32_t;using b=uint8_t;using wide=uint64_t;
using Bytes=std::vector<b>;
template<class T>using V=std::vector<T>;
constexpr u inf=~0u;
inline u get(std::istream& in){
    u x;in.read(reinterpret_cast<char*>(&x),4);assert(in);return x;
}
struct Part{u from,to,w,a;};
struct Input{
    V<u> r;
    u n=0,p=0;
    Bytes truth;
    bool read(std::istream&in,std::istream&ref){
        if(in.peek()==EOF){assert(ref.peek()==EOF);return false;}
        r.resize(get(in));in.read(reinterpret_cast<char*>(r.data()),4*r.size());assert(in);
        n=0;for(u x:r)n+=x>>8;
        p=get(ref);assert(p<n);truth.resize(n);
        ref.read(reinterpret_cast<char*>(truth.data()),n);assert(ref);return true;
    }
};
struct Frame{
    u n=0,mark=0,m=0,thick=0;
    V<Part> parts; // thick a<256 or terminal a=256 with to its compressed rank
    V<Part> begin; // V in letter order, to is V rank
    V<u> letter; // V rank -> U rank
    V<u> row; // disposable dense reference
    Frame(const Input&input,u h):n(input.n){
        u p=input.p;
        std::array<u,256> occ{},base{};
        for(auto x:input.r)occ[x&255]+=x>>8;
        std::exclusive_scan(occ.begin(),occ.end(),base.begin(),0u);
        occ=base;
        struct Thin{u a,at,w;};
        V<Thin> thin;
        auto add=[&](u x,u w,u a,bool keep){
            if(w==0)return;
            auto&f=occ[a];
            if(keep){
                if(p-x<w)mark=m+p-x;
                if(!parts.empty()&&parts.back().a==256)parts.back().w+=w;
                else parts.push_back({x,m,0,256}),parts.back().w=w;
                thin.push_back({a,m,w});
                m+=w;
            }else{
                ++thick;parts.push_back({x,f,w,a});
            }
            f+=w;
        };
        u x=0,old=256;
        for(auto v:input.r){
            u w=v>>8,a=v&255;assert(w&&old!=a);
            if(w>h&&p-x<w){
                add(x,p-x,a,false);add(p,1,a,true);add(p+1,x+w-p-1,a,false);
            }else add(x,w,a,w<=h);
            x+=w;old=a;
        }
        assert(x==n&&m);
        std::array<u,256> thinfreq{};
        for(auto z:thin)thinfreq[z.a]+=z.w;
        std::array<u,256> stream{};
        std::exclusive_scan(thinfreq.begin(),thinfreq.end(),stream.begin(),0u);
        letter.resize(m);
        for(auto z:thin){
            std::iota(letter.begin()+stream[z.a],letter.begin()+stream[z.a]+z.w,z.at);
            stream[z.a]+=z.w;
        }
        // Compute V spans from the gaps between the sorted strips.
        V<Part> image;for(auto z:parts)if(z.a<256)image.push_back(z);
        std::sort(image.begin(),image.end(),[](Part a,Part b){return a.to<b.to;});
        u rank=0,id=0;
        for(u a=0;a<256;a++){
            u j=base[a];
            auto gap=[&](u t){
                if(j<t){begin.push_back({j,rank,t-j,a});rank+=t-j;}
            };
            while(id<image.size()&&image[id].a==a){
                auto z=image[id++];assert(j<=z.to);gap(z.to);j=z.to+z.w;
            }
            gap(occ[a]);assert(rank==stream[a]);
        }
        assert(rank==m&&id==image.size());
        row.resize(n);
        for(u i=0;i<parts.size();i++){
            auto z=parts[i];std::fill_n(row.begin()+z.from,z.w,i);
        }
    }
};
struct Band{u begin,end,w,dst,v,a;}; // path[begin..end] incl terminal
struct Visit{u j,x,w,stop;};
struct Trace{
    V<Band> bands;
    V<Visit> path;
    Trace(const Frame&f,const Bytes&truth){
        for(auto z:f.begin){
            u start=z.from,stop=z.from+z.w;
            while(start<stop){
                u width=stop-start,x=start,at=path.size();
                for(;;){
                    auto j=f.row[x];auto p=f.parts[j];
                    assert(x-p.from<p.w);
                    path.push_back({j,x,0,0});
                    width=std::min(width,p.w-(x-p.from));
                    x=p.to+(x-p.from);
                    if(p.a==256)break;
                    assert(path.size()<=f.n);
                }
                u end=path.size()-1;
                for(u i=at;i<=end;i++){path[i].w=width;path[i].stop=end;}
                bands.push_back({at,end,width,x,z.to+start-z.from,z.a});
                start+=width;
            }
        }
        // No additional information from truth enters tracing.
        V<u> op(f.m,inf),next(f.m);
        for(u id=0;id<bands.size();id++){
            auto z=bands[id];
            for(u j=0;j<z.w;j++){
                u v=z.v+j,u0=z.dst+j;
                assert(op[u0]==inf);op[u0]=id;next[u0]=f.letter[v];
            }
        }
        u u0=f.mark;u cursor=0;
        for(u i=0;i<f.m;i++){
            assert(op[u0]<bands.size());
            auto z=bands[op[u0]];op[u0]=inf;
            assert(cursor+z.end-z.begin<truth.size());
            for(u x=z.end;x>z.begin;x--)assert(truth[cursor++]==f.parts[path[x-1].j].a);
            assert(truth[cursor++]==z.a);u0=next[u0];
        }
        assert(u0==f.mark&&cursor==f.n);
    }
    u visits()const{return path.size()-bands.size();}
};
// Packed lists of reference bands through each input strip, in *row* order.
struct Routes{
    V<u> ids,head,rank,common;
    const Trace&t;
    Routes(const Frame&f,const Trace&trace):t(trace){
        auto&v=t.path;
        head.assign(f.parts.size()+1,0);
        for(u i=0;i<v.size();i++)head[v[i].j+1]++;
        std::partial_sum(head.begin(),head.end(),head.begin());
        auto curs=head;
        ids.resize(v.size());rank.resize(v.size());common.resize(v.size());
        for(u i=0;i<v.size();i++)ids[curs[v[i].j]++]=i;
        for(u j=0;j<f.parts.size();j++){
            u x=f.parts[j].from;
            std::sort(ids.begin()+head[j],ids.begin()+head[j+1],[&](u a,u b){return v[a].x<v[b].x;});
            for(u q=head[j];q<head[j+1];q++){
                u i=ids[q];rank[i]=q;
                assert(x==v[i].x&&v[i].j==j);x+=v[i].w;
            }
            assert(x==f.parts[j].from+f.parts[j].w);
        }
        // common[i] = maximum number of subsequent displacements with
        // identical target strip/gap IDs at this and next reference visit.
        for(u i=v.size();i-->0;){
            auto j=v[i].j;
            if(rank[i]+1==head[j+1])continue;
            u b=ids[rank[i]+1];
            if(v[i].stop==i){assert(b==v[b].stop);common[i]=inf;continue;}
            if(v[i+1].j==v[b+1].j){
                assert(rank[b+1]==rank[i+1]+1);
                auto c=common[i+1];common[i]=c==inf?inf:c+1;
            }
        }
    }
    template<class F>void classes(u from,u stop,u width,F&&fn)const{
        for(u a=from;a<stop;){
            u b=a+1;
            while(b<stop&&common[ids[b-1]]>=width)b++;
            fn(a,b);a=b;
        }
    }
    u size(u a,u b)const{
        assert(a<b);auto&x=t.path[ids[a]];auto&y=t.path[ids[b-1]];
        return y.x+y.w-x.x;
    }
};
}
