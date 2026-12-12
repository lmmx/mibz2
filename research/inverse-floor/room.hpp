#pragma once
#include "rowline.hpp"
namespace room{
using namespace residence;
constexpr u address=(1u<<20)-1;
enum Mode:u{Mono,Delta,Explicit,Palette,Overflow};
struct alignas(64) Line {
    u word[16];
    static Mode select(const LineContent&s){
        if(s.dis<=1)return Mono;
        if(s.hi-s.lo<256)return Delta;
        if(s.k<=10)return Explicit;
        if(s.dis<=5)return Palette;
        for(u j=0;j<s.k;j++)if(s.n[j]>1)return Overflow;
        return Explicit;
    }
    // A carrier starts with a 20-bit next slot and 2 bits of length.
    // Only the ten high bits in each are used by the shared header.
    void scatter(u origin,u offset,u bits,u value){
        assert(bits<=24&&value<(1u<<bits));
        u i=origin+offset/10,r=offset%10;
        while(bits){
            u w=std::min(bits,10-r);
            assert(i<16);word[i++]|=(value&((1u<<w)-1))<<(22+r);
            r=0;value>>=w;bits-=w;
        }
    }
    u gather(u origin,u offset,u bits)const{
        u i=origin+offset/10,r=offset%10;assert(i+1<16);
        wide x=(word[i]>>22)|wide(word[i+1]>>22)<<10;
        if(bits>10){
            assert(i+3<16);
            x|=(wide(word[i+2]>>22)<<20)|(wide(word[i+3]>>22)<<30);
        }
        return u(x>>r)&((1u<<bits)-1);
    }
    void pack(const LineContent&s,Mode tag){
        assert(s.k&&tag<Overflow&&tag==select(s));
        std::fill_n(word,16,0u);
        for(u j=0;j<s.k;j++){
            assert(s.to[j]<=address&&s.n[j]&&s.n[j]<=3);
            word[j]=s.to[j]|((s.n[j]-1)<<20);
        }
        word[0]|=u(tag)<<30;
        if(tag==Explicit){
            auto*v=reinterpret_cast<unsigned char*>(word);
            for(u j=0;j<s.k;j++){
                word[j]|=b(s.w[j]>>16)<<22;
                if(s.n[j]>1){
                    assert(s.k<=10);
                    v[40+2*j]=b(s.w[j]>>8);
                    v[41+2*j]=b(s.w[j]);
                }
            }
        }else if(tag==Palette){
            u changes=0,id=0;
            for(u j=0;j<s.k;j++){
                if(j&&s.w[j]==s.w[j-1])continue;
                if(j)changes|=1u<<(j-1);
                scatter(2,id++*24,24,s.w[j]);
            }
            assert(id<=5);word[0]|=(changes&255)<<22;
            word[1]|=(changes>>8)<<22;
        }else{
            for(u h=0;h<3;h++)word[h]|=u(b(s.lo>>(8*h)))<<22;
            if(tag==Delta)for(u j=1;j<s.k;j++)
                scatter(3,(j-1)*8,8,s.w[j]-s.lo);
        }
    }
    u read(u slot,u record)const{
        u kind=word[0]>>30;
        if(kind<=Delta){
            u v=u(b(word[0]>>22))|(u(b(word[1]>>22))<<8)|(u(b(word[2]>>22))<<16);
            if(kind==Delta&&slot)v+=gather(3,(slot-1)*8,8);
            return v;
        }
        if(kind==Explicit){
            u a=b(record>>22);
            if(!((record>>20)&3))return a<<16;
            assert(slot<10);
            const auto*v=reinterpret_cast<const unsigned char*>(word);
            return (a<<16)|(u(v[40+2*slot])<<8)|v[41+2*slot];
        }
        u mask=b(word[0]>>22)|(u(word[1]>>22)<<8);
        u index=std::popcount(mask&((1u<<slot)-1));
        assert(index<5);return gather(2,index*24,24);
    }
};
static_assert(sizeof(Line)==64&&alignof(Line)==64);
struct Table{
    V<Line> data;
    u raw=0,start=0;
    // Trusted compiled programs. All bzip2 byte and check obligations
    // here, including a quartet whose count is in another line.
    bool emit(Bytes&v,u expect,u&events)const{
        u x=start,left=raw,crc=~0u,a=256,same=0;events=0;
        v.clear();
        while(left){
            if(x>=raw||(events&&x==start))return false;
            auto&line=data[x>>4];u j=x&15;
            auto r=line.word[j];
            x=r&address;u n=1+((r>>20)&3);
            if(n>left||n>3)return false;
            left-=n;events++;
            u letters=line.read(j,r);
            for(u k=0;k<n;k++){
                u c=b(letters>>16);letters<<=8;
                if(same==4){
                    for(u j=0;j<c;j++){v.push_back(b(a));crc=feed(crc,b(a));}
                    a=256;same=0;
                }else{
                    v.push_back(b(c));crc=feed(crc,b(c));
                    same=c==a?same+1:1;a=c;
                }
            }
        }
        return x==start&&same!=4&&~crc==expect;
    }
    wide size()const{return 8+64*data.size();}
};
struct Stats{
    u before=0,sweeps=0,bad=0,changed=0,active=0;
    u lines[4]{},entries[4]{},len[4]{};
};
struct Make{
    // Rank selector is the grant. No trajectory or raw bytes
    // from the oracle are consumed on this side.
    Marked p;
    V<u> psi;
    Stats z;
    void refresh(Bytes&mask,u x){
        assert(mask[x]);u y=psi[x],d=1;
        while(!mask[y]){assert(d<3);y=psi[y];d++;}
        p.d[x]=d;p.next[x]=y;
    }
    void solve(const Bytes&l,u primary,Bytes&mask,Table&t){
        auto n=p.n=u(l.size());assert(n&&n<=900000&&primary<n&&mask.size()==n&&mask[primary]);
        std::array<u,256> freq{};
        for(b v:l)freq[v]++;
        std::exclusive_scan(freq.begin(),freq.end(),freq.begin(),0u);
        psi.resize(n);
        for(u j=0;j<n;j++)psi[freq[l[j]]++]=j;
        z={};p.d.assign(n,0);p.next.resize(n);p.spell.resize(n);p.slot.resize(n);
        for(u x=0;x<n;x++){
            if(mask[x])z.before++;
            u y=psi[x],s=psi[y];
            p.spell[x]=(u(l[y])<<16)|(u(l[s])<<8)|l[psi[s]];
        }
        // Inspect each current layout against the same pre-sweep
        // choice. Only add new observations between sweeps.
        V<u> add;
        for(;;){
            add.clear();
            z.sweeps++;p.k=0;
            for(u a=0;a<n;a+=16){
                u k=0;
                for(u x=a;x<std::min(n,a+16);x++)if(mask[x]){
                    refresh(mask,x);p.slot[x]=k++;p.k++;
                }
            }
            for(u a=0;a<n;a+=16){
                LineContent s;s.read(p,a);
                if(s.k&&Line::select(s)==Overflow){
                    z.bad++;
                    for(u j=0;j<s.k;j++)if(s.n[j]>1)add.push_back(psi[s.x[j]]);
                }
            }
            if(add.empty())break;
            for(u x:add){assert(!mask[x]);mask[x]=1;z.changed++;}
        }
        assert(p.k==z.before+z.changed);
        t.data.assign((n+15)/16,{});t.raw=n;t.start=p.id(primary);
        for(u a=0;a<n;a+=16){
            LineContent s;s.read(p,a);if(!s.k)continue;
            auto tag=Line::select(s);assert(tag<Overflow);
            auto&ref=t.data[a>>4];ref.pack(s,tag);
            z.lines[tag]++;z.active++;z.entries[tag]+=s.k;
            for(u j=0;j<s.k;j++)z.len[s.n[j]]++;
        }
    }
    void check(const Table&t)const{
        for(u x=0;x<p.n;x++)if(p.d[x]){
            auto&line=t.data[x>>4];u j=p.slot[x],v=line.word[j];
            assert((v&address)==p.id(p.next[x])&&1+((v>>20)&3)==p.d[x]);
            u ignore=8*(3-p.d[x]);
            assert(!((line.read(j,v)^p.spell[x])>>ignore));
        }
    }
};
inline wide consume(const Bytes&v){
    u i=0;wide sum=0;
    while(i+8<=v.size()){
        wide word;std::memcpy(&word,v.data()+i,8);sum+=word;i+=8;
    }
    while(i<v.size())sum+=v[i++];
    return sum;
}
}
