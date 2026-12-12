#pragma once
#include "projection.hpp"
#include <filesystem>
#include <iomanip>
#include <sstream>
namespace diag {
inline Column from(const Bytes& l,int p) {
    Column c;
    c.n=int(l.size()); c.primary=p;
    for (int i=0;i<c.n;++i) {
        if (!i || l[i]!=l[i-1]) c.runs.push_back({i,0,1,l[i]});
        else ++c.runs.back().len;
    }
    auto f=counts(c);
    for (auto& r:c.runs) {r.dest=f[r.symbol]; f[r.symbol]+=r.len;}
    return c;
}
inline Column encode(Bytes b) {
    int n=int(b.size());
    vector<int> order(n);
    std::iota(order.begin(),order.end(),0);
    std::stable_sort(order.begin(),order.end(),[&](int x,int y) {
        for (int k=0;k<n;++k) if (b[(x+k)%n]!=b[(y+k)%n]) return b[(x+k)%n]<b[(y+k)%n];
        return false;
    });
    int p=0;
    Bytes l;
    for (int j=0;j<n;++j) {
        if (!order[j]) p=j;
        l.push_back(b[(order[j]+n-1)%n]);
    }
    return from(l,p);
}
inline Bytes file(const std::string& path) {
    std::ifstream f(path,std::ios::binary);
    if (!f) throw std::runtime_error(path);
    return Bytes(std::istreambuf_iterator<char>(f),{});
}
inline Column read(const std::string& base) {
    auto b=file(base+".coded");
    Reader r{b,80};
    return unpack(r);
}
inline std::string stem(const std::string& dir,int block) {
    std::ostringstream p;
    p<<dir<<'/'<<std::setw(3)<<std::setfill('0')<<block;
    return p.str();
}
inline uint32_t crc(const Bytes& b) {
    static auto t=[](){
        std::array<uint32_t,256> a{};
        for (uint32_t j=0;j<256;++j) {
            uint32_t v=j<<24;
            for (int k=0;k<8;++k) v=(v<<1)^((v>>31)*0x04c11db7U);
            a[j]=v;
        }
        return a;
    }();
    uint32_t v=~0u;
    for (Byte c:b) v=(v<<8)^t[(v>>24)^c];
    return ~v;
}
struct Dense {
    vector<int> psi;
    Bytes f;
    int period=0;
    explicit Dense(const Column& c):psi(c.n),f(c.n) {
        for (auto t:c.runs) for (int j=0;j<t.len;++j) {
            psi[t.dest+j]=t.source+j;
            f[t.dest+j]=Byte(t.symbol);
        }
        int x=c.primary;
        do { ++period; x=psi[x]; } while (x!=c.primary);
    }
    std::optional<Bytes> scalar(int p, vector<Patch>* edits=nullptr) const {
        Bytes z;
        int last=-1,k=0;
        for (size_t i=0;i<f.size();++i,p=psi[p]) {
            int a=f[p];
            if (k==4) {
                if (edits) edits->push_back({p,last,a});
                z.insert(z.end(),a,Byte(last)); k=0; last=-1;
            } else {
                k=(a==last?k+1:1); last=a; z.push_back(Byte(a));
            }
        }
        if (k==4) return {};
        return z;
    }
};
template<class Test> void synthetic(Test test) {
    for (int a:{2,3}) for (int n=1,lim=a;n<=(a==2?10:7);++n,lim*=a)
        for (int j=0;j<lim;++j) {
            Bytes l;
            for (int i=0,u=j;i<n;++i,u/=a) l.push_back(Byte((u%a)*255/(a-1)));
            auto c=from(l,0);
            for (int i=0;i<n;++i) { c.primary=i; test(c); }
        }
    for (int a:{0,65,255}) for (int k=4;k<=32;++k) for (int count:{0,1,65,255}) {
        Bytes b(k,Byte(a));
        b.push_back(Byte(count)); b.insert(b.end(),4,Byte(count)); b.push_back(11);
        auto c=encode(b);
        for (int i=0;i<c.n;++i) { c.primary=i; test(c); }
    }
}
} // namespace diag
