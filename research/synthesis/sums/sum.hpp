#pragma once
#include "../between/circuit.hpp"
#include <asm/prctl.h>
#include <sys/syscall.h>
#include <unistd.h>
namespace sums {
using namespace between;
constexpr U C=2048;
constexpr U H0=65535;
constexpr U mid=2*(H0+2-C);
constexpr U slots=(9*H0-16*(C-1))/4+1;
static_assert(mid==126978&&slots==139266&&8*(C-1)==16376);
// The fixed displacement is an experimental single-copy placement.
// A separate GS implementation uses any suitably provisioned array.
extern "C" { alignas(4096) U row[MASK+1]; }
inline U bind_one(U x,U w){
    U k=w+(x>=mid)*(8192-C);
    U v=(x>>1)+C-1-k;
    return 8*k+4*(x&1)+(v<<16);
}
inline U expand(U q){return ((q&H0)+8*(q>>16)-8*(C-1))/4;}
inline U word(U q){return q>>3&(C-1);}
inline void ramp(U*d,U x,U w,U n){
    auto const lo=_mm256_setr_epi32(0,4,65536,65540,131072,131076,196608,196612);
    auto const hi=_mm256_setr_epi32(4,65536,65540,131072,131076,196608,196612,262144);
    auto z=_mm256_add_epi32(_mm256_set1_epi32(bind_one(x,w)&~4u),x%2?hi:lo);
    for(U i=0;i<n;i+=8){
        fill8(d+i,z);z=_mm256_add_epi32(z,_mm256_set1_epi32(4u<<16));
    }
}
inline void range(U*d,U x,U w,U n){
    if(x<mid&&x+n>mid){
        U k=mid-x;
        ramp(d,x,w,k);x+=k;d+=k;n-=k;
    }
    ramp(d,x,w,n);
}
inline bool covered(const Data&d){return U(d.m)<=slots&&d.dict.size()<=C;}
template<int mode>[[gnu::noinline]]inline void construct(const Data&d,U*k,U*dest){
    int cursor[256];int t=0,last=-1;
    for(auto b:d.bands){
        int a=d.dict[b.code].back();
        if(a!=last)cursor[a]=t;
        if constexpr(mode==2) range(k+t,b.source,b.code,b.end-t);
        else put(k+t,rec(b),b.end-t);
        last=a;t=b.end;
    }
    for(int i=0;i<d.m;i++){
        U q=k[cursor[d.letters[i]]++];
        if constexpr(mode==1)q=bind_one(q&MASK,q>>D);
        dest[i]=q;
    }
}
struct Normal{
    const U*b;size_t x;
    inline U step(){
        U y=b[x];x=y&MASK;return y>>D;
    }
};
struct Fixed{
    size_t x;
    inline U step(){
        U y=row[x];x=y&MASK;return y>>D;
    }
};
struct GS{
    unsigned long old=0;
    explicit GS(const U*data){
        long a=syscall(SYS_arch_prctl,ARCH_GET_GS,&old);assert(!a);
        long b=syscall(SYS_arch_prctl,ARCH_SET_GS,data);assert(!b);
    }
    ~GS(){long a=syscall(SYS_arch_prctl,ARCH_SET_GS,old);assert(!a);}
    GS(const GS&)=delete;GS&operator=(const GS&)=delete;
};
template<bool relative>struct Add{
    size_t u,v;const U *a;
    Add(int x,const U*b):u(4*(x&1)),v(x/2+C-1),a(b){}
    inline U step(){
        size_t q;
        if constexpr(relative){
            asm("movzwl %%gs:-16376(%1,%2,8),%k0\n\tmovzwl %%gs:-16374(%1,%2,8),%k2"
                :"=&r"(q),"+r"(u),"+r"(v):"m"(*(const U(*)[slots])a));
        }else{
            asm("movzwl row-16376(%1,%2,8),%k0\n\tmovzwl row-16374(%1,%2,8),%k2"
                :"=&r"(q),"+r"(u),"+r"(v):"m"(row));
        }
        u=q;return U(u>>3)&(C-1);
    }
};
template<typename T>[[gnu::noinline]]W use(T w,int n){
    W z=0;for(;n>=8;n-=8)for(int i=0;i<8;i++)z=5*z+w.step();
    for(int i=0;i<n;++i)z=5*z+w.step();
    return z;
}
}
