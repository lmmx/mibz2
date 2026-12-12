#pragma once
#include "fill.hpp"
#include <utility>
namespace actions {
constexpr U high=0x8080808080808080ULL;
struct Transfer {
    U state, token;
    template<bool one> inline U read(const Dictionary &x,int j)const{
        return x.lookup<one>(B(state>>(8*j)),B(token>>(8*j)));
    }
};
struct Cut {
    P until;
    B book, keep;
    Pair extra;
};
inline U pack(X a,X b,X c,X d,X e,X f,X g,X h){
    X x=_mm_unpacklo_epi16(_mm_unpacklo_epi8(a,b),_mm_unpacklo_epi8(c,d));
    X y=_mm_unpacklo_epi16(_mm_unpacklo_epi8(e,f),_mm_unpacklo_epi8(g,h));
    return _mm_cvtsi128_si64(_mm_unpacklo_epi32(x,y));
}
template<int i> inline X receive(const Compiled &t,U u,X &s){
    auto &x=t.row[B(u>>(56-7*i))];
    X v=_mm_shuffle_epi8(x.token,s);
    s=_mm_shuffle_epi8(x.next,s);
    return v;
}
inline int group(const Compiled &x,U bits,X &state,Transfer &p,bool &stop){
    X before=state;
    X a=receive<0>(x,bits,state),q=state;
    X b=receive<1>(x,bits,state),r=state;
    X c=receive<2>(x,bits,state),s=state;
    X d=receive<3>(x,bits,state),t=state;
    X e=receive<4>(x,bits,state),u=state;
    X f=receive<5>(x,bits,state),v=state;
    X g=receive<6>(x,bits,state),w=state;
    X h0=receive<7>(x,bits,state);
    U ending=pack(q,r,s,t,u,v,w,state);
    U prev=__builtin_bswap64(_pdep_u64(_pext_u64(bits,0x8102040810204000ULL),high));
    p.state=(((ending<<8)|B(_mm_cvtsi128_si32(before)))&~high)|prev;
    p.token=pack(a,b,c,d,e,f,g,h0);
    U bad=ending&high;
    stop=bad!=0;
    if(stop)p.token=_bzhi_u64(p.token,__builtin_ctzll(bad)+1);
    return x.count(p.token);
}
inline int last(const Transfer &p,int count,int pos,const Compiled &x,const Dictionary &d,const Codes &c){
    if(!count)return pos-x.depth[B(p.state)];
    for(int i=0;i<8;i++){
        int size=x.counts[B(p.token>>(8*i))];
        if(count>size){count-=size;continue;}
        U word=p.read<false>(d,i);
        int y=pos+i*7-x.depth[B(p.state>>(8*i))];
        for(int j=0;j<count;j++,word>>=8)y+=c.primary[B(word)];
        return y;
    }
    __builtin_trap();
}
struct Result {
    int pos, words;
    P packets, jobs;
};
__attribute__((noinline)) inline Result scan(const B *base,int at,const Codes *codes,const Compiled *t,
                        const Dictionary *dict,const P *runs,int n,Transfer *data,Cut *cuts){
    P p=0,m=0;
    int total=0;
    for(int j=0;j<n;j++){
        int a=runs[j]&7;
        int left=(runs[j]>>8)*50;
        auto &book=t[a];
        X state=_mm_setzero_si128();
        for(;;){
            auto *b=base+((at-1)>>3);
            int shift=(at-1)&7;
            bool stop;int h;
            for(;;){
                U x;memcpy(&x,b,8);
                h=group(book,__builtin_bswap64(x)<<shift,state,data[p++],stop);
                if(stop||left<=h)break;
                at+=56;b+=7;left-=h;total+=h;
            }
            int take=min(h,left),extra=256;
            at=last(data[p-1],take,at,book,dict[a],codes[a]);
            total+=take;left-=take;
            if(left){
                extra=codes[a].exception(base,at);
                at+=codes[a].primary[extra];
                total++;left--;
            }
            cuts[m++]={p,B(a),B(take),Pair(extra)};
            if(extra==codes[a].eob)return {at,total,p,m};
            if(!left)break;
            state=_mm_setzero_si128();
        }
    }
    __builtin_trap();
}
template<bool one,size_t...I> inline void expand(const Transfer &p,const Dictionary &x,B *&dst,
                                                std::index_sequence<I...>){
    U v[]={p.read<one>(x,I)...};
    for(U word:v){
        memcpy(dst,&word,8);
        dst+=word>>56;
    }
}
template<bool one> inline B *batch(P &i,const Cut &e,const Transfer *p,const Dictionary &x,B *dst){
    while(i<e.until){
        B *q=dst;
        expand<one>(p[i++],x,dst,std::make_index_sequence<8>());
        if(i==e.until)dst=q+e.keep;
    }
    return dst;
}
__attribute__((noinline)) inline int recover(const Dictionary *d,const Transfer *p,const Cut *c,P n,B *base){
    B *out=base;
    P j=0;
    for(P h=0;h<n;h++){
        auto &x=d[c[h].book];
        if(x.n==1)out=batch<true>(j,c[h],p,x,out);
        else out=batch<false>(j,c[h],p,x,out);
        if(c[h].extra!=256)*out++=c[h].extra;
    }
    return int(out-base);
}
} // namespace actions
