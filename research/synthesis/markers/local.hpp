#pragma once
#include "../ranks/cells.hpp"
#include <immintrin.h>
namespace markers {
using namespace ordercode;
using U=uint64_t;
inline U mask(int s){return s==64?~U(0):(U(1)<<s)-1;}
inline int pop(U z){return __builtin_popcountll(z);}
inline int ctz(U z){assert(z);return __builtin_ctzll(z);}
inline int select(U z,int k){
    assert(k>=0&&k<pop(z));return ctz(_pdep_u64(U(1)<<k,z));
}
// At most 2b bins in a packet. Prefix counts <= b.
struct Sums {
    U groups,part[16],ones,all;
    int width,s;
    explicit Sums(int b){
        width=32-__builtin_clz(b);s=64/width;
        ones=~U(0)/mask(width);
        // If width does not divide 64 the repunit starts too high.
        ones>>=64-s*width;
        all=mask(width);
        assert(2*b<=s*s&&(2*b+s-1)/s<=16);
    }
    void clear(int bins){
        groups=0;std::fill_n(part,(bins+s-1)/s,U(0));
    }
    int field(U word,int k)const{return (word>>(k*width))&all;}
    U suffix(int k)const{return ones&~mask((k+1)*width);}
    int get(int i)const{return field(groups,i/s)+field(part[i/s],i%s);}
    void add(int i){groups+=suffix(i/s);part[i/s]+=suffix(i%s);}
};
struct Loss {int rank,time;};
struct Packet {
    int n=0; // width on entry
    vector<Loss> lost; // in entry order, time within packet
};
struct Work {
    int bins=0,cross=0,hit=0,groups=0,heavy=0;
};
inline vector<Packet> packets(const vector<int>& d,int b,Work& report){
    int m=d.size(),q=(m+b-1)/b;
    assert(m>0&&b>=1&&b<=32);
    // Sort references to both candidate bins by (packet,bin).
    vector<int> count(q+2),buf(2*m),at(2*m),local(m),id;
    auto bin=[&](int j){return d[j/2]/b+(j&1);};
    for(int j=0;j<2*m;j++)++count[bin(j)+1];
    std::partial_sum(count.begin(),count.end(),count.begin());
    for(int j=0;j<2*m;j++)buf[count[bin(j)]++]=j;
    for(int i=0;i<q;i++)count[i]=2*b*i;
    for(int j:buf)at[count[(j/2)/b]++]=j;
    vector<U> used;
    vector<int> owner(m);
    vector<Packet> out(q+1);
    Sums sum(b);
    for(int block=0;block<q;block++){
        int start=block*b,l=std::min(b,m-start);
        auto& p=out[q-block];p.n=m-start;
        id.clear();used.clear();
        for(int j=2*start;j<2*(start+l);j++){
            int a=at[j],t=bin(a);
            if(id.empty()||id.back()!=t){id.push_back(t);used.push_back(0);}
            if(!(a&1))local[a/2]=int(id.size())-1;
        }
        sum.clear(id.size());report.bins+=id.size();
        report.groups+=(id.size()+sum.s-1)/sum.s;
        for(int i=start;i<start+l;i++){
            int h=local[i];
            int k=d[i]%b+sum.get(h);
            int free=b-pop(used[h]);
            assert(id[h]==d[i]/b&&id[h+1]==id[h]+1);
            if(k>=free){++h;k-=free;++report.cross;}
            int u=select(mask(b)&~used[h],k),pos=id[h]*b+u;
            assert(pos>=d[i]&&pos<=d[i]+i-start&&pos<p.n);
            owner[pos]=i-start;used[h]|=U(1)<<u;sum.add(h);
            ++report.hit;report.heavy+=h>=sum.s;
        }
        for(int j=0;j<int(id.size());j++){
            for(U y=used[j];y;y&=y-1){
                int x=id[j]*b+ctz(y);p.lost.push_back({x,owner[x]});
            }
        }
        assert(int(p.lost.size())==l);
    }
    return out;
}
}
