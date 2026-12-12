#pragma once
#include "table.hpp"
namespace once{
struct Direct:Store {
    template<bool early,bool count>inline void one(U t,U u,U w,W r){
        if constexpr(early){
            W x=table[t],p=data(x);U j=id(x);
            int k=bits(p); // 0,11,22,33
            bool full=k==33;
            if constexpr(count){
                s.prefix+=full&&!ready(r);
                s.blocked+=data(r)>=(1ull<<(44-k));
                s.both+=ready(r);
            }
            if(full|(data(r)>=(1ull<<(44-k))))r=waiting|empty(u);
            W b=(data(r)<<B)|w;
            U to=ready(r)?j:u;
            U link=ready(r)?id(r):j;
            table[to]=(cat(p,b,k)<<D)|link;
        }else {
            if constexpr(count)s.tail+=data(r)>=(1ull<<44);
            if(data(r)>=(1ull<<44))r=empty(u);
            table[t]=waiting|(((data(r)<<B)|w)<<D)|id(r);
        }
        if constexpr(count){++s.stored;s.up+=early;s.down+=!early;}
    }
    template<bool early,bool count>inline void span(const uint8_t*l,int s0,int iend,U t,U w,int mark){
        if constexpr(count)++s.groups;
        for(int i=s0;i<iend;++i,++t){
            U u=cursor[l[i]]++;W r=table[u];
            if(i==mark){origin=u;r=empty(u)|waiting;if constexpr(count)++s.at_mark;}
            one<early,count>(t,u,w,r);
        }
    }
    template<bool count=false>[[gnu::noinline]]void make(const Data&d){
        s={};clear(d.m);setup(d);auto l=d.letters.data();
        for(int i=0;i<d.m;){
            auto r=rows[i];int end=i+r.len;U t=r.start;
            while(t<cursor[r.a]&&i<end){
                int k=std::min(int(cursor[r.a]-t),end-i);
                span<true,count>(l,i,i+k,t,r.code,d.mark);
                i+=k;t+=k;
            }
            if(i<end)span<false,count>(l,i,end,t,r.code,d.mark);
            i=end;
        }
    }
};
struct View{
    vector<H>buf;
    void resize(int n){buf.resize(n+4);}
    [[gnu::noinline]]void each(const U*a,int m,U x){
        H*out=buf.data();
        for(int i=0;i<m;++i){
            U z=a[x];out[i]=z>>D;x=id(z);
        }
    }
    [[gnu::noinline]]void many(const W*e,int m,U x){
        H*out=buf.data();H*end=out+m;
        do{
            W z=e[x];x=id(z);W p=data(z);
            W fields=_pdep_u64(p,0x07ff07ff07ff07ffull);
            std::memcpy(out,&fields,8);
            out+=(bits(p)*3)>>5;
        }while(out<end);
        assert(out==end);
    }
};
}
