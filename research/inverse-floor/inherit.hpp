#pragma once
#include "rootline.hpp"
namespace inherit {
using namespace rooted;
// First d little endian raw letters, high byte d.
inline u lex(u word){
    u v=word>>24;
    return ((word&255)<<18)+(((word>>8)&255)<<10)+(((word>>16)&255)<<2)+v;
}
// The stable order of a token stream. No rotation ranks here.
struct Sorter{
    V<u> ord,tmp;
    void order(const V<u>&a,bool by_d){
        ord.resize(a.size());std::iota(ord.begin(),ord.end(),0u);
        tmp.resize(a.size());
        for(u r=0;r<4;r++){
            std::array<u,256> pos{};
            auto shift=(by_d?(2u-r)&3:(3u-r)&3)*8;
            for(u w:a)++pos[(w>>shift)&255];
            std::exclusive_scan(pos.begin(),pos.end(),pos.begin(),0u);
            for(u z:ord)tmp[pos[(a[z]>>shift)&255]++]=z;
            ord.swap(tmp);
        }
        for(u j=1;j<a.size();j++){
            auto code=[&](u i){u v=lex(a[i]);return by_d?(a[i]>>24<<26)+v:v;};
            assert(code(ord[j-1])<code(ord[j])||(code(ord[j-1])==code(ord[j])&&ord[j-1]<ord[j]));
        }
    }
};
// All selected y, presenting the preceding word, then entry and
// lengths at the low ranks (and optionally the single primary).
struct Source {
    V<u> w;
    Bytes low;
    u entry=0,skip=0,force=0;
};
struct Recover:Sorter{
    V<u> perm;
    void run(const Source&s,bool forward){
        order(s.w,!forward);
        perm.clear();perm.reserve(s.w.size());
        if(forward)perm=ord;
        else{
            std::array<u,4> next{},end{};
            for(u i=0;i<ord.size();i++)++end[s.w[i]>>24];
            std::inclusive_scan(end.begin(),end.end(),end.begin());
            for(u i=1;i<4;i++)next[i]=end[i-1];
            for(u j=0;j<ord.size();j++){
                u d=j<s.low.size()?s.low[j]:(s.force&&j==s.entry?s.force:3);
                assert(d&&d<=3&&next[d]<end[d]);perm.push_back(ord[next[d]++]);
            }
            assert(next==end);
        }
    }
    Bytes collect(const Source&s)const{
        u x=s.entry;Bytes out;
        for(u k=0;k<perm.size();k++){
            x=perm[x];assert(k+1==perm.size()||x!=s.entry);
            u w=s.w[x];
            for(u j=0;j<w>>24;j++)out.push_back(b(w>>(8*j)));
        }
        assert(x==s.entry&&s.skip<out.size());
        std::rotate(out.begin(),out.begin()+s.skip,out.end());
        return out;
    }
};
struct FromRanks{
    // Uses the true lap only to define the supplied stream and check it.
    V<u> which,labels,src,token,rows,colour,dist,lf;
    Source s;
    u n=0,k=0,low=0;
    bool forward=false;
    void make(const V<u>&rank,const Bytes&raw,u limit,u rule){
        n=raw.size();low=limit;
        forward=rule==2;
        auto reset=[&](u j){return rank[j]<low||(!j&&rule==0);};
        u start=0;while(!reset(start))++start;
        dist.resize(n);colour.resize(n);which.assign(n,inf);token.resize(n);
        labels.resize(n);lf.resize(n);rows.clear();
        for(u j=start,d=0,r=0;r<n;r++){
            if(reset(j))d=0;
            auto x=rank[j];
            dist[x]=d;colour[x]=d%3;
            if(!colour[x])which[x]=0;
            auto prev=j?j-1:n-1;
            labels[x]=raw[prev];lf[x]=rank[prev];
            j=forward?(j+1==n?0:j+1):prev;d++;
        }
        k=0;for(u x=0;x<n;x++)if(which[x]!=inf){
            which[x]=k++;rows.push_back(x);
        }
        s.w.assign(k,0);s.low.clear();s.force=0;
        if(!forward)s.low.resize(low);
        src.resize(k);
        u got=0;
        for(u j=start,r=0;r<n;){
            auto x=rank[j];assert(which[x]!=inf);
            u v=0,d=0;
            do{
                if(!j){s.entry=which[x];s.skip=d;got++;}
                v|=u(raw[j])<<(8*d);d++;r++;
                if(++j==n)j=0;
            }while(which[rank[j]]==inf);
            assert(d<=3);
            u y=rank[j];auto ix=which[x],iy=which[y];
            if(!forward){
                if(x<low)s.low[x]=d;
                else if(!rule&&x==rank[0])s.force=d;
                else assert(d==3);
            }else assert(d==3||y<low);
            s.w[iy]=token[x]=(d<<24)+v;src[ix]=iy;
        }
        assert(got==1);
    }
};
}
