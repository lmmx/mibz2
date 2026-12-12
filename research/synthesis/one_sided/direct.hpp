#pragma once
#include "../anonymous/tape.hpp"
namespace direct {
using namespace anonq;
// Static predecessor directory on a partial interval exchange. Each
// target interval returns an affine translation and a valid width.
struct Piece {
    int l,h,shift,a; // negative letter means thin
};
struct Directory {
    int n,step;
    vector<Piece> piece;
    vector<int> at;
    Directory(const Atlas& g,int bits=5):n(g.n),step(bits) {
        int l=0,k=0;
        for(auto b:g.thick) {
            if(l<b.l)piece.push_back({l,b.l,-k,-1});
            piece.push_back({b.l,b.l+b.w,b.f-b.l,b.a});
            k+=b.w;l=b.l+b.w;
        }
        if(l<n)piece.push_back({l,n,-k,-1});
        size_t i=0;
        for(int x=0;x<n;x+=(1<<step)){
            while(piece[i].h<=x)++i;
            at.push_back(int(i));
        }
    }
    int find(int x,int&extra)const {
        int i=at[x>>step];
        while(x>=piece[i].h){++i;++extra;}
        return i;
    }
};
struct Band{int x,w,s,n;};
struct Chart {
    vector<Band> b; Bytes bytes; // byte words over heavy arrows, in reverse
    int probes=0,maxdepth=0,hits=0,once=0;
    long long charged=0;
    bool good=false;
    Chart(const Atlas& g) {
        Directory table(g);
        int remaining=g.n;
        for(auto gap:g.gap[1]){
            for(int y=gap.row;y<gap.row+gap.w;){
                int w=gap.row+gap.w-y,p=y,s=int(bytes.size());
                for(;;){
                    ++hits;
                    int i=table.find(p,probes);
                    auto h=table.piece[i];w=std::min(w,h.h-p);
                    p+=h.shift;
                    if(h.a<0)break;
                    bytes.push_back(h.a);
                    if(int(bytes.size())-s>=remaining)return;
                }
                int n=int(bytes.size())-s;
                charged+=(n+1LL)*w;
                if(w>remaining/(n+1))return;
                remaining-=(n+1)*w;
                b.push_back({p,w,s,n});maxdepth=std::max(maxdepth,n);
                y+=w;
                once+=(w==1?n:0);
            }
        }
        good=remaining==0;
    }
};
}
