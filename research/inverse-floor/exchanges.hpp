#pragma once
#include "payload.hpp"
namespace payload {
struct Flip {
    // One new predecessor at each of 3 old text cuts, in TEXT order.
    std::array<u,3> row,t,pos;
    u first,stop,cost=0;
    int delta=0;
    bool fixed=true;
    u left()const{return pos[0];}
    u right()const{return pos[2];}
    u bit(const Block&z)const{return z.bits[z.runs[first].s]-z.beg;}
    void write(const Block&z,V<u>&syms,Bytes&col,Front h)const{
        for(u j=0;j<3;j++)col[row[(j+1)%3]]=z.l[row[j]];
        for(u i=first;i<stop;i++){
            auto r=z.runs[i];
            u k=h.rank(col[r.x]);assert(k);
            assert(syms.at(r.s)==z.symbol.at(r.s));syms[r.s]=k+1;
        }
    }
};
struct Survey {
    V<Flip> flips;u possible=0,admit=0,timeout=0;
    template<u CAP=128>
    void find(const Block&z,const Lap&l){
        possible=admit=timeout=0;flips.clear();Front f=z.used;
        for(u i=0;i<z.runs.size();f.rank(z.l[z.runs[i++].x])){
            if(!i||i+3>z.runs.size())continue;
            if(z.runs[i].w+z.runs[i+1].w+z.runs[i+2].w!=3)continue;
            auto x=z.runs[i].x;
            if(z.l[x]==z.l[x+2])continue;
            ++possible;
            b c=z.l[l.psi[x]];bool safe=true;
            for(u k=0;k<3;k++)safe&=l.cut[x+k]&&z.l[x+k]!=c&&z.l[l.psi[x+k]]==c;
            if(!safe)continue;
            Flip a;a.row={x,x+1,x+2};
            std::sort(a.row.begin(),a.row.end(),[&](u m,u n){return l.when[m]<l.when[n];});
            std::array<b,3> sub{};
            for(u k=0;k<3;k++){
                auto p=a.row[k];a.pos[k]=l.before[p];a.t[k]=l.when[p];
                sub[a.row[(k+1)%3]-x]=z.l[p];
            }
            if(z.l[x-1]==sub[0]||(x+3<z.n&&z.l[x+3]==sub[2]))continue;
            assert(a.pos[0]<a.pos[1]&&a.pos[1]<a.pos[2]);
            ++admit;
            Front left=f,right=f;u j=i;
            while(j<z.runs.size()&&j-i<CAP){
                auto r=z.runs[j];b value=z.l[r.x];
                u original=left.rank(value),other=right.rank(j<i+3?sub[j-i]:value);
                assert(original&&other&&original+1==z.symbol.at(r.s));
                if(original!=other){
                    auto&h=z.book(r.s);
                    int d=int(h.len[other+1])-int(h.len[original+1]);
                    a.delta+=d;a.fixed&=!d;a.cost++;
                }
                ++j;
                if(j>=i+3&&left==right)break;
            }
            if(j<z.runs.size()&&!(left==right)){timeout++;continue;}
            a.first=i;a.stop=j;flips.push_back(a);
        }
    }
};
}
