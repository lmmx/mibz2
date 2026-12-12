#pragma once
#include "../between/circuit.hpp"
namespace early {
using namespace between;
using Y=uint8_t;
constexpr U page=65536, low=page-1,high=MASK-low;
inline U code(U x){return x>>D;}
inline U loc(U x){return x&MASK;}
inline U tag(U x){return x&high;}
inline U index(U x){return x&low;}
struct alignas(8) Wide {U y,w;};
struct Directory{
    U a,t,w,l;
};
struct Scratch{
    Work v;V split;
    vector<Wide>wide;
    vector<Directory>dir;
    Bytes letter;
    int n;
    U seed,b1;
    void reset(int m){
        n=m;v.resize(m);
        split.resize(MASK+8);wide.resize(m+8);dir.resize(m);
        letter.resize(MASK+8);
    }
    [[gnu::noinline]]void compose(){
        U*a=v.A.data(),*e=split.data();
        b1=tag(a[seed]);
        for(int i=0;i<n;++i){
            U x=a[i];e[i]=(x&~high)|tag(a[loc(x)]);
        }
    }
    [[gnu::noinline]]void big(const Data&d){
        int cursor[256],last=-1,t=0;
        for(auto b:d.bands){
            int j=d.dict[b.code].back();
            if(j!=last)cursor[j]=t;
            put(v.K.data()+t,rec(b),b.end-t);t=b.end;last=j;
        }
        auto a=wide.data();auto k=v.K.data();
        for(int i=0;i<d.m;++i){U x=k[cursor[d.letters[i]]++];a[i]={loc(x),code(x)};}
    }
    // T coordinates. Emit W(t) at t and advance to N(B(t)).
    template<bool look, bool tiny=false>[[gnu::noinline]]int through(const Data&d){
        U cnt[256]{},cursor[256]{},g[256]{};
        int t=0;
        for(auto b:d.bands){
            int a=d.dict[b.code].back();
            cnt[a]+=b.end-t;t=b.end;
        }
        U p=0;
        for(int i=0;i<256;i++){
            if(index(p)+cnt[i]>page)p=(p+low)&~low;
            cursor[i]=p;g[i]=tag(p);p+=cnt[i];
        }
        assert(p<=MASK+1);
        auto e=split.data();
        auto l=d.letters.data();auto h=letter.data();auto z=dir.data();
        U f[256];std::copy_n(cursor,256,f);
        t=0;
        for(auto b:d.bands){
            int a=d.dict[b.code].back(),s=b.source;
            U len=b.end-t,y=f[a];f[a]+=len;
            z[s]={U(a),y,U(b.code)<<D,len};
            if constexpr(look&&!tiny)std::memcpy(h+y,l+s,len);
            t=b.end;
        }
        // Find the first T position by advancing to the mark in S.
        // Copy it separately because the code there no longer stores
        // all bits of its destination after binding.
        U initial=~0u,second=0;
        if constexpr(!tiny){
            for(int i=0;i<n;){
                auto q=z[i];
                for(U j=0;j<q.l;++j){
                    U y=cursor[l[i+j]]++;
                    if constexpr(look)e[q.t+j]=q.w|index(y)|g[h[y]];
                    else e[q.t+j]=q.w|y;
                }
                if(U(d.mark-i)<q.l)initial=q.t+(d.mark-i);
                i+=q.l;
            }
        }else{
            Queue q(d);
            for(int i=0;i<n;){
                auto w=z[i];
                for(U j=0;j<w.l;++j){
                    int a=l[i+j];U y=cursor[a]++;
                    auto&b=q.ready(a);
                    U u=loc(b.base++);--b.left;
                    e[w.t+j]=w.w|index(y)|g[l[u]];
                }
                if(U(d.mark-i)<w.l)initial=w.t+(d.mark-i);
                i+=w.l;
            }
        }
        assert(initial<p);
        if constexpr(look){
            // Follow the initial post-letter position one step.
            // q0=B^-1(mark), q1=N(mark). Its high bits come from
            // the mark letter. q2's high bits were stored at q0.
            second=tag(e[initial]);
            seed=index(e[initial])|g[d.letters[d.mark]];
            b1=second;
        }else seed=loc(e[initial]);
        return p;
    }
};
}
