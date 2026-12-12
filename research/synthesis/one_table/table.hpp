#pragma once
#include "../between/circuit.hpp"
namespace once{
using namespace between;
constexpr int B=11;
constexpr U radix=(1u<<B);
constexpr W waiting=1ull<<63;
constexpr W symbols=(1ull<<45)-1;
constexpr W unit=1ull<<D;
constexpr W id(W x){return x&MASK;}
constexpr W data(W x){return (x>>D)&symbols;}
constexpr bool ready(W x){return x>=waiting;}
constexpr W empty(U i){return unit|i;}
inline int bits(W h){return 63-__builtin_clzll(h);}
constexpr W cat(W p,W q,int n){return p^((q^1)<<n);}
struct Stats{
    L up=0,down=0,prefix=0,blocked=0,tail=0,oversize=0,band_cut=0,both=0;
    L stored=0,at_mark=0,groups=0;
};
struct Row{U start,len,a,code;};
struct Store {
    vector<W> e;
    vector<Row> rows;
    V single;
    U cursor[256],limit[256];
    W*table=nullptr;
    U origin=~0u;Stats s{};
    void reset(int n){
        e.resize(n+8);rows.resize(n);single.resize(n+8);table=e.data();s={};
    }
    void clear(int n){
        for(int i=0;i<n;++i)table[i]=empty(i);
    }
    void setup(const Data&d){
        U t=0;int last=-1;
        for(auto b:d.bands){
            int a=d.dict[b.code].back();
            if(a!=last)cursor[a]=t;
            rows[b.source]={t,b.end-t,U(a),U(b.code)};
            last=a;t=b.end;
        }
    }
    // In-place right arm extension. For endpoints that have only
    // an incoming event, the array is a set of waiting suffixes.
    template<int K,bool count>
    inline void prepend(U t,U u,U w,W y){
        if constexpr(count)++s.down;
        if(data(y)>=(1ull<<(K*B))){
            if constexpr(count)++s.tail;
            y=empty(u);
        }
        table[t]=waiting|(((data(y)<<B)|w)<<D)|id(y);
        if constexpr(count)++s.stored;
    }
    template<int K,bool count>
    inline void extend(U t,U u,U w,W y){
        if constexpr(count)++s.up;
        W x=table[t];U j=id(x);W q=data(x);
        if(q>=(1ull<<(K*B))){
            table[j]=(q<<D)|t;j=t;q=1;
            if constexpr(count){++s.stored;++s.prefix;}
        }
        int k=bits(q);
        if(!ready(y)){
            // u has no earlier endpoint. It can inherit this arm.
            table[u]=(cat(q,radix|w,k)<<D)|j;
        }else{
            if constexpr(count)++s.both;
            if(data(y)>=(1ull<<(K*B-k))){
                // q and w fit. Leave the ready suffix in place.
                if constexpr(count)++s.blocked;
                y=empty(u);
            }
            W b=(data(y)<<B)|w;
            table[j]=(cat(q,b,k)<<D)|id(y);
        }
        if constexpr(count)++s.stored;
    }
    template<int K,bool count,bool up>
    inline void run(const uint8_t* l,int i,int stop,U t,U w,int mark){
        if constexpr(count)++s.groups;
        for(;i<stop;++i,++t){
            U u=cursor[l[i]]++;
            W r=table[u];
            if(i==mark){
                origin=u;r=empty(u)|waiting;
                if constexpr(count)++s.at_mark;
            }
            if constexpr(up)extend<K,count>(t,u,w,r);
            else prepend<K,count>(t,u,w,r);
        }
    }
    template<int K,bool count=false,bool both=true>
    [[gnu::noinline]]void build(const Data&d){
        static_assert(K>0&&K<=4);
        s={};clear(d.m);setup(d);auto l=d.letters.data();
        for(int i=0;i<d.m;){
            auto r=rows[i];int end=i+r.len;U t=r.start;
            if constexpr(both){
                // Earliest consumed prefix known from a single pair
                // of counters. It can grow only within the same band.
                while(t<cursor[r.a]&&i<end){
                    int k=std::min(int(cursor[r.a]-t),end-i);
                    run<K,count,true>(l,i,i+k,t,r.code,d.mark);
                    i+=k;t+=k;
                }
                if constexpr(count)s.band_cut+=i<end&&t!=r.start;
            }
            if(i<end)run<K,count,false>(l,i,end,t,r.code,d.mark);
            i=end;
        }
    }
    // Same order of writes, true one-step T links.
    [[gnu::noinline]]void individual(const Data&d){
        setup(d);
        for(int i=0;i<d.m;){
            auto r=rows[i];U w=r.code<<D;
            for(U j=0;j<r.len;++j){
                U y=cursor[d.letters[i+j]]++;single[r.start+j]=w|y;
            }
            if(U(d.mark-i)<r.len)origin=single[r.start+d.mark-i]&MASK;
            i+=r.len;
        }
    }
};
}
