#pragma once
#include "../couples/geometry.hpp"
#include <immintrin.h>
#include <iostream>
#include <random>
namespace between {
using namespace adjacent;
using W=uint64_t;
using V=vector<U>;
using L=long long;
constexpr int D=18;
constexpr U MASK=(1u<<D)-1;
inline U rec(Band b){return (b.code<<D)|b.source;}
inline W pair(U x,U y){return (W(x>>D)<<32)|y;}
struct Seg {
    U base,left;
    explicit Seg(Band b,int i):base(rec(b)),left(b.end-i){}
    Seg()=default;
};
struct Queue {
    Seg c[256];int off[256];
    const Band*b;
    explicit Queue(const Data&d){
        b=d.bands.data();int last=-1,i=0,t=0;
        for(Band v:d.bands){
            int a=d.dict[v.code].back();
            if(last!=a){
                assert(a>last);
                c[a]=Seg(v,t);off[a]=i;last=a;
            }
            t=v.end;++i;
        }
        assert(t==d.m);
    }
    inline Seg& ready(int a){
        Seg&z=c[a];
        if(!z.left){int j=++off[a];z=Seg(b[j],b[j-1].end);}
        return z;
    }
    // Strictly positive n. Callback (first record, length).
    template<typename F>inline void pull(int a,U n,F&&f){
        auto&r=ready(a);
        while(n>r.left){
            f(r.base,r.left);
            n-=r.left;int j=++off[a];r=Seg(b[j],b[j-1].end);
        }
        f(r.base,n);r.base+=n;r.left-=n;
    }
};
struct Perm{W lane,rank;};
struct Masks{
    Perm v[256]{};
    Masks(){
        for(int i=1;i<256;i++){
            W l=0,r=0,q=0;
            for(int j=0;j<8;j++)if(i>>j&1){l|=1ull<<(j*8);r|=q++<<(j*8);}
            v[i]={l,r};
        }
    }
    inline W order(int mask,int at)const{return v[mask].rank+v[mask].lane*at;}
};
inline const Masks tab{};
inline __m256i series(U v){
    return _mm256_add_epi32(_mm256_set1_epi32(v),_mm256_setr_epi32(0,1,2,3,4,5,6,7));
}
inline void fill8(U*d,__m256i v){_mm256_storeu_si256((__m256i*)d,v);}
inline __m256i get8(const U*d){return _mm256_loadu_si256((const __m256i*)d);}
inline __m256i reorder(const U*d,W u){
    return _mm256_permutevar8x32_epi32(get8(d),_mm256_cvtepu8_epi32(_mm_cvtsi64_si128(u)));
}
inline void put(U* d,U k,U n){
    // Segments arrive left to right. Seven positions of slack are
    // available beyond each last store and never retained in the answer.
    for(U i=0;i<n;i+=8)fill8(d+i,series(k+i));
}
inline void copy(U*d,const U*s,U n){
    for(U i=0;i<n;i+=8)fill8(d+i,get8(s+i));
}
struct Work{
    V A,K,parts,order;
    vector<W> Z,ctrl;
    void resize(int m){
        A.resize(m+8);K.resize(m+8);parts.resize(m);order.resize(m);
        Z.resize(m);ctrl.resize((m+7)/8);
    }
    [[gnu::noinline]]void single(const Data&d){
        int cursor[256],last=-1,t=0;
        for(auto b:d.bands){
            int j=d.dict[b.code].back();
            if(j!=last)cursor[j]=t;
            put(K.data()+t,rec(b),b.end-t);t=b.end;last=j;
        }
        auto a=A.data(),k=K.data();
        for(int i=0;i<d.m;++i)a[i]=k[cursor[d.letters[i]]++];
    }
    [[gnu::noinline]]void compact(const Data&d){
        Queue q(d);auto a=A.data();
        for(int i=0;i<d.m;++i){
            auto&z=q.ready(d.letters[i]);a[i]=z.base++;--z.left;
        }
    }
    [[gnu::noinline]]void second(int m){
        auto a=A.data();auto z=Z.data();
        for(int i=0;i<m;++i){U x=a[i];z[i]=pair(x,a[x&MASK]);}
    }
    template<int H>[[gnu::noinline]]int windows(const Data&d){
        int n=0;
        Queue q(d);U cnt[256]{},shift[256],keys[256],k[H+8];
        for(int i=0;i<d.m;i+=H){
            int h=std::min(H,d.m-i),u=0;U p=0;
            for(int s=i;s<i+h;s++){
                int a=d.letters[s];
                U y=cnt[a]++;if(!y)keys[u++]=a;
                order[s]=y;
            }
            for(int j=0;j<u;++j){
                int a=keys[j];shift[a]=p;
                q.pull(a,cnt[a],[&](U start,U len){
                    parts[n++]=(len<<D)|(start&MASK);
                    put(k+p,start,len);p+=len;
                });
                cnt[a]=0;
            }
            for(int s=i;s<i+h;s++){
                U y=order[s]+shift[d.letters[s]];order[s]=y;
                A[s]=k[y];
            }
        }
        return n;
    }
    template<int H>[[gnu::noinline]]void transfer(int m,int n){
        U k[H+8];int t=0;
        for(int i=0;i<m;i+=H){
            int h=std::min(H,m-i),p=0;
            do{
                U b=parts[t++],l=b>>D;
                copy(k+p,A.data()+(b&MASK),l);p+=l;
            }while(p<h);
            for(int j=i;j<i+h;++j)Z[j]=pair(A[j],k[order[j]]);
        }
        assert(t==n);
    }
    [[gnu::noinline]]int masks(const Data&d){
        int n=0;Queue q(d);alignas(32) U k[16];
        for(int i=0;i<d.m;i+=8){
            int h=std::min(8,d.m-i),u=(1<<h)-1;
            W z=0;std::memcpy(&z,d.letters.data()+i,h);
            auto v=_mm_cvtsi64_si128(z);
            W control=0;U p=0;
            do{
                int a=d.letters[i+__builtin_ctz(u)];
                int m=_mm_movemask_epi8(_mm_cmpeq_epi8(v,_mm_set1_epi8(a)))&u;
                u^=m;control+=tab.order(m,p);
                q.pull(a,__builtin_popcount(m),[&](U start,U len){
                    parts[n++]=(len<<D)|(start&MASK);
                    fill8(k+p,series(start));p+=len;
                });
            }while(u);
            ctrl[i/8]=control;
            fill8(A.data()+i,reorder(k,control));
        }
        return n;
    }
    [[gnu::noinline]]void repeat(int m,int n){
        alignas(32) U k[16],out[8];int t=0;
        for(int i=0;i<m;i+=8){
            int h=std::min(8,m-i),p=0;
            do{
                U b=parts[t++];fill8(k+p,get8(A.data()+(b&MASK)));p+=b>>D;
            }while(p<h);
            fill8(out,reorder(k,ctrl[i/8]));
            for(int j=0;j<h;++j)Z[i+j]=pair(A[i+j],out[j]);
        }
        assert(t==n);
    }
};
}
