#pragma once
#include "../diagonal/test.hpp"
#include <immintrin.h>
namespace field {
using namespace diag;
using U = std::uint64_t;
enum Type { X, D, H, M }; // outside, dollar, hexadecimal, hyphen
enum Group { NONE, DH, HH, HM, MH, GROUPS };
constexpr int PHASE[37]={0,DH,HH,HH,HH,HH,HH,HH,HH,HM,MH,HH,HH,HH,HM,MH,HH,HH,HH,HM,MH,HH,HH,HH,HM,MH,HH,HH,HH,HH,HH,HH,HH,HH,HH,HH,HH};
constexpr Type type(int a) {
    return a=='$'?D:a=='-'?M:
        ((a>='0' && a<='9') || (a>='a' && a<='f') || (a>='A' && a<='F'))?H:X;
}
constexpr Group group(int a,int b) {
    if(b==H) return a==H?HH:a==D?DH:a==M?MH:NONE;
    if(b==M && a==H) return HM;
    return NONE;
}
inline int pop(U x){return __builtin_popcountll(x);}
using Bits=vector<U>;
inline int mass(const Bits& x) {
    int n=0;
    for(U y:x) n+=pop(y);
    return n;
}
inline bool bit(const Bits& v,int i) {return (v[i/64]>>(i%64))&1;}
inline void set(Bits& v,int i) { v[i/64]|=U(1)<<(i%64); }
inline int words(int n) { return (n+63)/64; }
struct Packet {
    U mask;
    int address;
    int count;
};
struct Stream {
    vector<Packet> v;
    int w=0;
    void pack(Bits& b,const Bits& src)const {
        unsigned p=0;
        for(auto t:v) {
            unsigned i=p/64,j=p%64;
            U z=_pext_u64(src[t.address],t.mask);
            b[i]|=z<<j;
            if(j+t.count>64) b[i+1]|=z>>(64-j);
            p+=t.count;
        }
        assert(int(p)==w);
    }
    void place(Bits& dest,const Bits& b)const {
        unsigned p=0;
        for(auto t:v) {
            unsigned i=p/64,j=p%64;
            U z=b[i]>>j;
            if(j+t.count>64) z|=b[i+1]<<(64-j);
            dest[t.address]|=_pdep_u64(z,t.mask);
            p+=t.count;
        }
        assert(int(p)==w);
    }
    void append(int ordinal) {
        if(v.empty() || v.back().address!=ordinal/64) {
            assert(v.empty() || v.back().address<ordinal/64);
            v.push_back({0,ordinal/64,0});
        }
        v.back().mask|=U(1)<<(ordinal%64);
        ++v.back().count;++w;
    }
};
struct Counts {
    long extract=0,deposit=0,edge=0,source=0,dest=0,forward=0,backward=0;
    long single=0,setup=0,ports=0,groups=0,records=0;
};
struct Pair { int a,b; };
struct Map {
    Stream source,target;
    void move(const Bits& in,Bits& out,Bits& tmp,Counts& h,bool rev)const {
        auto& s=rev?target:source;
        auto& t=rev?source:target;
        tmp.assign(words(s.w),0);
        s.pack(tmp,in);
        t.place(out,tmp);
        h.extract+=s.v.size();h.deposit+=t.v.size();h.edge+=s.w;
        h.source+=in.size();h.dest+=out.size();
        if(rev) ++h.backward;else ++h.forward;
    }
};
struct Fields {
    Map moves[GROUPS][GROUPS];
    std::array<int,GROUPS> size{};
    int dollars=0;
    // The only input here is the rank-order L runs and their histogram.
    // For each c the two tapes are read in increasing occurrence order.
    // Predecessor labels and following buckets meet in this order.
    void build(const Column& c,Counts& h) {
        auto b=counts(c);
        dollars=b['$'+1]-b['$'];
        std::array<Bytes,256> before,after;
        auto scan=[&](auto action){
            int f=0;
            for(auto r:c.runs) {
                int i=r.source,end=i+r.len;
                while(i<end) {
                    while(i>=b[f+1]) ++f;
                    int j=std::min(end,b[f+1]);
                    action(r.symbol,f,j-i);
                    i=j;
                }
            }
        };
        scan([&](int l,int f,int w){
            if(type(f)>=H) before[f].insert(before[f].end(),w,Byte(group(type(l),type(f))));
            if(type(l)>=H) after[l].insert(after[l].end(),w,Byte(group(type(l),type(f))));
            h.setup++;
        });
        // Source side, concatenating the F buckets in order.
        for(int c=0;c<256;++c) {
            assert(before[c].size()==after[c].size());
            h.ports+=before[c].size();
            for(unsigned j=0;j<before[c].size();++j) {
                int a=before[c][j],z=after[c][j];
                if(a) {
                    if(z)moves[a][z].source.append(size[a]);
                    ++size[a];++h.groups;
                }
            }
        }
        // Target side. Emit one monotone mask stream for each previous
        // group and L byte, then concatenate them by that byte.
        std::array<vector<Stream>,256> masks;
        for(auto& a:masks)a.resize(GROUPS*GROUPS);
        std::array<int,256> occ{};
        std::array<int,GROUPS> dst{};
        scan([&](int l,int f,int w){
            int z=group(type(l),type(f));
            if(z && type(l)>=H) for(int i=0;i<w;++i) {
                int a=before[l][occ[l]+i];
                if(a) masks[l][a*GROUPS+z].append(dst[z]+i);
            }
            if(z)dst[z]+=w;
            occ[l]+=w;
        });
        assert(size==dst);
        for(int a=1;a<GROUPS;++a)for(int z=1;z<GROUPS;++z){
            auto& m=moves[a][z];
            auto& t=m.target;
            for(auto& v:masks) {
                auto& k=v[a*GROUPS+z];
                t.v.insert(t.v.end(),k.v.begin(),k.v.end());t.w+=k.w;
            }
            assert(t.w==m.source.w);
            h.records+=m.source.v.size()+t.v.size();
            for(auto p:t.v) h.single+=p.count==1;
        }
    }
    std::array<Bits,37> phase;
    int solve(Counts& h) {
        Bits tmp;
        phase[1].assign(words(size[DH]),~U(0));
        if(size[DH]%64)phase[1].back()=(U(1)<<(size[DH]%64))-1;
        int last=1,k=size[DH];
        for(int j=2;j<=36;++j) {
            int a=PHASE[j-1],b=PHASE[j];
            phase[j].assign(words(size[b]),0);
            moves[a][b].move(phase[j-1],phase[j],tmp,h,false);
            int m=mass(phase[j]);
            if(m<k) last=j;
            k=m;
        }
        // All such images are injective. No loss after the last
        // shrinkage. Pull the valid suffix back through that prefix.
        for(int j=last;j>1;--j) {
            int a=PHASE[j-1],b=PHASE[j];
            std::fill(phase[j-1].begin(),phase[j-1].end(),0);
            moves[a][b].move(phase[j],phase[j-1],tmp,h,true);
        }
        return k;
    }
};
} // namespace field
