#pragma once
#include "badge.hpp"
namespace sharedloan{
using namespace badge;
struct End{
    u base=0,left=0;
    u pos()const{return base+left;}
};
template<u P>struct Pool{
    static_assert(std::has_single_bit(P)&&P>=8);
    static constexpr u mask=P-1;
    Bytes data;
    V<u> prev;
    u used=0,bound=0,grown=0,split=0,piece=0;
    void reset(u n,u k){
        used=piece=split=grown=0;
        assert(k&&wide(n)+wide(k)*mask<(1ULL<<32));
        bound=(n+k*mask)/P;
        if(prev.size()<bound)prev.resize(bound);
        u extent=bound*P+16;
        if(data.size()<extent){grown=extent-data.size();data.resize(extent);}
    }
    u take(End&q,u n){
        if(q.left<n){
            split+=q.left>0||n>P;
            do{
                assert(used<bound);
                n-=q.left;prev[used]=q.base;
                q.base=used++*P;q.left=P;
            }while(q.left<n);
        }
        q.left-=n;
        return q.pos();
    }
    static u room(u pos){return P-(pos&mask);}
    u then(u pos)const{
        assert((pos>>std::countr_zero(P))<used);
        auto t=prev[pos/P];
        assert(t<pos-(pos&mask));return t;
    }
    template<class F>void visit(u pos,u n,F use)const{
        while(n){
            u m=std::min(n,room(pos));
            assert(pos+m<=used*P);
            use(data.data()+pos,m);
            n-=m;if(n)pos=then(pos);
        }
    }
    void fill(End&q,b a,u n){
        u pos=take(q,n);
        if(n==1){data[pos]=a;return;}
        while(n){
            u m=std::min(n,room(pos));
            std::memset(data.data()+pos,a,m);
            n-=m;if(n)pos=then(pos);
        }
    }
    wide read(u pos,u n)const{
        if(!n)return 0;
        assert(n<=8);
        wide v=0;u z=0;
        visit(pos,n,[&](const b*x,u m){std::memcpy(reinterpret_cast<b*>(&v)+z,x,m);z+=m;});
        return __builtin_bswap64(v)>>(8*(8-n));
    }
    void write(End&q,wide w,u n){
        if(!n)return;
        assert(n<=8);
        auto x=__builtin_bswap64(w);
        auto p=reinterpret_cast<const b*>(&x)+8-n;
        u pos=take(q,n);
        while(n){
            u m=std::min(n,room(pos));
            std::memcpy(data.data()+pos,p,m);
            n-=m;if(n){pos=then(pos);p+=m;}
        }
    }
    void copy(End&q,u src,u n){
        u dest=take(q,n);
        if(n<=room(dest)&&n<=room(src)){
            if(n)std::memcpy(data.data()+dest,data.data()+src,n);
            return;
        }
        piece++;
        while(n){
            u m=std::min(n,std::min(room(dest),room(src)));
            assert(dest+m<=src||src+m<=dest);
            std::memcpy(data.data()+dest,data.data()+src,m);
            n-=m;if(!n)break;
            dest=m==room(dest)?then(dest):dest+m;
            src=m==room(src)?then(src):src+m;
        }
    }
    wide held()const{return data.capacity()+4*prev.capacity();}
};
struct Sum{
    wide sum=0,c=0;
    u fill=0;
    void chunk(const b*p,u n){
        auto end=p+n;
        if(fill){
            while(fill<8&&p!=end)c|=wide(*p++)<<(8*fill++);
            if(fill==8){sum+=c;fill=0;c=0;}
        }
        while(end-p>=8){
            wide x;std::memcpy(&x,p,8);sum+=x;p+=8;
        }
        while(p!=end)c|=wide(*p++)<<(8*fill++);
    }
    wide finish(){
        while(fill){sum+=b(c);c>>=8;fill--;}
        return sum;
    }
};
}
