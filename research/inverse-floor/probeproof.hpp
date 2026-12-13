#pragma once
#include "twins.hpp"
#include "late.hpp"
#include <sstream>
#if __has_include(<bzlib.h>)
#include <bzlib.h>
#else
extern "C" int BZ2_bzBuffToBuffDecompress(char*,unsigned int*,char*,unsigned int,int,int);
#endif
namespace probeproof{
using namespace twins;
using Word=std::uint16_t;
struct Independent{
    Bytes stream,check;
    // Copy the exact marker, block header and body unmodified into
    // a one-block wrapper. Its combined CRC is the same block CRC.
    void read(const Block&z,const Bytes&data,const Bytes&expect){
        u n=z.end-z.start;
        stream.assign(4+(n+80+7)/8,0);
        std::memcpy(stream.data(),"BZh9",4);
        payload::Writer w{stream,32};
        payload::Cursor c{data,z.start};
        while(n){u k=std::min(16u,n);w.put(k,c.read(k));n-=k;}
        assert(c.pos==z.end);
        w.put(16,0x1772);w.put(16,0x4538);w.put(16,0x5090);
        w.put(16,z.crc>>16);w.put(16,z.crc&65535);
        u limit=900000;check.resize(limit);
        int r=BZ2_bzBuffToBuffDecompress(reinterpret_cast<char*>(check.data()),&limit,
          reinterpret_cast<char*>(stream.data()),stream.size(),0,0);
        assert(!r&&limit==expect.size()&&!std::memcmp(check.data(),expect.data(),limit));
    }
};
struct Certificate{
    u group,lo,hi;
    V<u> indices;
};
using File=std::array<V<Certificate>,431>;
inline File load(const char*path){
    File q;
    std::ifstream f(path);assert(f);
    std::string line;assert(std::getline(f,line)&&line.starts_with("block\tgroup"));
    while(std::getline(f,line)){
        std::istringstream in(line);
        u i,n,temp;Certificate r;
        assert(in>>i>>r.group>>r.lo>>r.hi);
        for(u j=0;j<7;j++)assert(in>>temp);
        assert(in>>n);
        if(!n)continue;
        for(u j=0;j<n;j++){
            if(j){char sep;assert(in>>sep&&sep==',');}
            u x;assert(in>>x);r.indices.push_back(x);
        }
        assert(in.eof());q.at(i).push_back(std::move(r));
    }
    return q;
}
struct Mutation{
    Bytes work;
    Block other;
    Independent lib;
    Lap one;
    V<u> runs;
    V<Twist> active;
    u lo=0,hi=0,flips=0,last32=0;
    void start(const Block&z,const Bytes&original){
        if(work.empty())work=original;
        runs=next_letter(z);
        last32=0;
    }
    void change(const Block&z,const Lap&l,const Certificate&r,const Bytes&original){
        active.clear();V<u> masks;
        for(u i:r.indices){
            Twist s;assert(Twist::make(z,l,runs,i,s));active.push_back(s);
            s.bits(z,[&](u k){masks.push_back(k);});
        }
        assert(!masks.empty());
        std::sort(masks.begin(),masks.end());
        lo=masks.front()/8;hi=masks.back()/8;
        assert(lo>=r.lo&&hi<=r.hi&&lo>=last32);
        last32=hi+32;
        other=altered(z,active,work);
        assert(other.p==z.p&&other.used==z.used&&other.which==z.which&&other.crc==z.crc);
        assert(other.beg==z.beg&&other.end==z.end&&other.n==z.n);
        for(u j=0;j<z.symbol.size();j++)
            if(z.symbol[j]<2||other.symbol[j]<2)assert(z.symbol[j]==other.symbol[j]);
        flips=0;
        // Check the entire re-encoded area, including partial bytes.
        for(u j=z.beg/8;j<(z.end+7)/8;j++){
            u bits=original[j]^work[j];
            if(bits)for(u k=0;k<8;k++)if(bits&(128>>k)){
                assert(flips<masks.size()&&masks[flips++]==8*j+k);
            }
        }
        assert(flips==masks.size());
        one.trace(other);
        assert(one.decoded.size()==l.decoded.size()&&one.decoded!=l.decoded);
        lib.read(z,work,one.decoded);
        std::memcpy(work.data()+lo,original.data()+lo,hi+1-lo);
    }
};
struct Prices{
    static constexpr u nSize=9;
    static constexpr std::array<u,nSize> size{1,4,8,16,32,64,256,4096,1u<<22};
    V<Word> hist[nSize];
    u bytes=0,count=0;
    void reset(u n){
        bytes=n;count=0;
        for(u j=0;j<nSize;j++)hist[j].assign((bytes+size[j]-1)/size[j],0);
    }
    template<u J>u tiles(const b*x,const b*y,u n){
        constexpr u g=size[J];
        auto&v=hist[J];u h=0,yes=0;
        for(;h<n/g;h++){
            bool different=std::memcmp(x+h*g,y+h*g,g)!=0;
            v[h]+=different;yes+=different;
        }
        if constexpr(g!=1)if(n%g){
            bool different=n<bytes||std::memcmp(x+h*g,y+h*g,n%g)!=0;
            v[h++] +=different;yes+=different;
        }
        for(;h<v.size();h++){v[h]++;yes++;}
        return yes;
    }
    void add(const b*x,const b*y,u n,std::ostream*out=nullptr){
        assert(count<65534);count++;
        n=std::min(n,bytes);
        // Count partial overlaps as changed when the new array ends.
        std::array<u,nSize> a{tiles<0>(x,y,n),tiles<1>(x,y,n),tiles<2>(x,y,n),
            tiles<3>(x,y,n),tiles<4>(x,y,n),tiles<5>(x,y,n),
            tiles<6>(x,y,n),tiles<7>(x,y,n),tiles<8>(x,y,n)};
        if(out){
            u first=0;
            while(first<n&&x[first]==y[first])first++;
            *out<<'\t'<<a[0]-(bytes-n)<<'\t'<<first;
            for(u z:a)*out<<'\t'<<z;
        }
    }
    void dump(std::ostream&h,u block,const char*name,u subset)const{
        V<u> v;
        for(u j=0;j<nSize;j++){
            v.assign(count+1,0);
            for(auto yes:hist[j]){assert(yes<=count);v[yes]++;}
            for(u r=0;r<=count;r++)if(v[r]){
                h<<block<<'\t'<<name<<'\t'<<subset<<'\t'<<bytes<<'\t'<<size[j]<<'\t'
                 <<count<<'\t'<<r<<'\t'<<v[r]<<'\n';
            }
        }
    }
};
struct View{
    const b*v;u n;
    template<class T>explicit View(const V<T>&x):v(reinterpret_cast<const b*>(x.data())),n(x.size()*sizeof(T)){}
};
using late::Frozen;
struct Target{
    Frozen t;late::Collector c;
    Bytes thick,chosen;
    static constexpr std::array<const char*,4> names{"out","pool","ops","marks"};
    void compute(const Block&z,const Lap&l){
        thick=late::colour(z.l);chosen.resize(z.n);
        for(u x=0;x<z.n;x++)chosen[l.when[x]]=thick[l.psi[x]];
        c.start(t);c.one(t,l.raw,chosen,0,z.n);c.done(t);c.seen.clear();
    }
    std::array<View,4> fields(const Lap&l)const{
        return {View(l.decoded),View(t.pool),View(t.ops),View(t.marks)};
    }
};
}
