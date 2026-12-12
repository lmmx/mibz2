#pragma once
#include "carrier.hpp"
#include <cmath>
namespace factor{
using namespace carrier;
inline wide fact(u k){
    assert(k<=16);
    wide z=1;for(u j=2;j<=k;j++)z*=j;
    return z;
}
inline u choose(u n,u k){
    if(k>n)return 0;
    assert(n<=18);
    u z=1;for(u j=1;j<=k;j++)z=z*(n-j+1)/j;
    return z;
}
struct Source{
    u n=0,start=0,crc=0;
    V<Line> line;
    Bytes k;
    void load(std::ifstream&src,u i){
        u tag[4];src.read((char*)tag,sizeof(tag));assert(src&&tag[0]==i);
        n=tag[1];start=tag[2];crc=tag[3];line.resize((n+15)/16);
        src.read((char*)line.data(),64*line.size());assert(src);
        k.assign(line.size(),0);
        u cursor=start,left=n;
        Bytes seen(n,0);
        while(left){
            assert(cursor<n&&!seen[cursor]);seen[cursor]=1;
            k[cursor>>4]++;
            u word=line[cursor>>4].word[cursor&15],d=1+((word>>20)&3);
            assert(d<=3&&d<=left);
            left-=d;cursor=word&address;
        }
        assert(cursor==start);
        for(u j=0;j<n;j++)assert(bool(seen[j])==((j&15)<k[j>>4]));
    }
    u to(u x)const{return line[x>>4].word[x&15]&address;}
    Group get(u h)const{
        Group g;
        for(u j=0;j<k[h];j++){
            const auto&l=line[h];
            u x=l.word[j],d=1+((x>>20)&3);
            g.push({16*h+j,d,l.read(j,x)});
        }
        g.order();return g;
    }
};
struct Alphabet{
    u k=0,t=0,offset[17]{},len[16]{},literal[16]{};
    u num[4]{};
    wide variants=1;
    void read(const Group&g,bool reversed=false){
        k=g.k;t=0;variants=1;std::fill_n(num,4,0);
        for(u j=0;j<k;j++){
            auto&x=g.a[j];u w=x.high(x.d);
            if(!j||x.d!=len[t-1]||w!=literal[t-1]){
                assert(!j||x.d>len[t-1]||(x.d==len[t-1]&&(reversed?w<literal[t-1]:w>literal[t-1])));
                offset[t]=j;len[t]=x.d;literal[t]=w;t++;num[x.d]++;
            }
        }
        offset[t]=k;
        for(u m=0;m<t;m++)variants*=fact(offset[m+1]-offset[m]);
        assert(variants<=fact(k));
    }
    u count_bits()const{
        assert(t>=2&&t<=16);
        return (t==2?1:t==3?2:6);
    }
    u shape_choices()const{return choose(k-1,t-1)*choose(t+2,2);}
    u shape_bits()const{return count_bits()+std::bit_width(shape_choices()-1);}
    u bits()const{
        auto payload=k==16?26:22+30*(16-k);
        assert(payload>=shape_bits());
        return payload-shape_bits();
    }
    u explicit_bits(u p)const{
        u z=t==2?0:2;
        z+=8*p;
        for(u j=0;j<t;j++)if(len[j]>p)z+=8*(len[j]-p);
        return z;
    }
    u subset_bits(u p)const{
        if(t==2)return explicit_bits(0);
        long double z=2+8*p;
        for(u d=1;d<=3;d++){
            if(d<=p){assert(num[d]<=1);continue;}
            auto values=1u<<(8*(d-p));
            for(u j=0;j<num[d];j++)z+=std::log2(static_cast<long double>(values-j)/(j+1));
        }
        return u(std::ceil(z-1e-9L));
    }
};
}
