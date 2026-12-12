#pragma once
#include "arising.hpp"
#include <stdexcept>
namespace own{
using namespace arising;
struct Nil {};
template<u Arm>struct Writer{
    static_assert(Arm<7);
    static constexpr bool immediate=!Arm,graded=Arm>=2,linked=Arm>=2&&Arm<=5;
    static constexpr u lanes=Arm==3||Arm==5?4:1,types=Arm==2||Arm==3?1:7;
    static constexpr u groups=(graded?16:1)*types;
    static constexpr u pad=32,tail=8;
    static constexpr u width=20;
    struct Heads{std::array<u,lanes> link{};u tail=0;};
    using Lists=std::conditional_t<immediate,Nil,
          std::conditional_t<linked,std::array<Heads,groups>,std::array<V<wide>,groups>>>;
    [[no_unique_address]] Lists bank;
    [[no_unique_address]] std::conditional_t<graded,Bytes,Nil> stack;
    V<Stub> seg;
    Bytes loan;
    u size=0,h=0,ready=0,issued=0,extra=0,small=0,rows=0,grown=0;
    void reset(u n,u count){
        assert(n<=mask);
        size=n;h=ready=issued=extra=small=rows=0;
        if constexpr(graded){stack.clear();stack.push_back(0);}
        if constexpr(linked)bank={};
        else if constexpr(!immediate)for(auto&x:bank)x.clear();
        seg.assign(count,{});
        grown=0;
        if(loan.size()<pad+n+tail){
            grown=pad+n+tail-loan.size();loan.resize(pad+n+tail);
        }
    }
    b* line(){return loan.data()+loan.size()-tail;}
    b* at(){return line()-size;}
    b* take(u n){assert(h+n<=size);h+=n;return line()-h;}
    void add(b x,u n){
        if(n==1)*take(1)=x;
        else if(n)std::memset(take(n),x,n);
    }
    wide recent(u n){
        if(!n)return 0;
        assert(n<=8&&n<=h);
        wide v;std::memcpy(&v,line()-h,8);
        return __builtin_bswap64(v)>>((8-n)*8);
    }
    void enter(){
        if constexpr(graded)stack.push_back(0);
    }
    void seal(u n){
        if constexpr(graded){
            assert(stack.size()>1);
            ready=stack.back();stack.pop_back();
            assert(n>8||!ready);
            stack.back()=b(std::max(u(stack.back()),ready));
        }
    }
    u address(u origin,u n)const{
        assert(origin+n==h&&n>8);
        if constexpr(graded)if(ready>=16)throw std::overflow_error("level field");
        return origin|((n&255)<<20)|(ready<<28);
    }
    void request(wide w,u n){
        if(n<=8){
            if(n){
                auto x=__builtin_bswap64(w);
                std::memcpy(take(n)+n-8,&x,8);
                extra+=8-n;small++;
            }
            return;
        }
        u tag=w>>32,src=tag&mask,rank=tag>>28;
        assert(src+n<=h&&((tag>>20)&255)==(n&255));
        auto p=take(n);issued++;
        if constexpr(immediate){
            std::memcpy(p,line()-src-n,n);
        }else{
            if constexpr(graded)stack.back()=b(std::max(rank+1,u(stack.back())));
            u g=rank*types+(types==1?0:group(n));
            assert(g<groups);
            wide v=src|(wide(n)<<20);
            auto&z=bank[g];
            if constexpr(linked){
                auto&head=z.link[z.tail++&(lanes-1)];
                v|=wide(head)<<40;
                std::memcpy(p,&v,8);
                head=h;
            }else z.push_back(v|(wide(h)<<40));
        }
    }
    void done(){
        assert(h==size);
        if constexpr(graded){
            assert(stack.size()==1);rows=stack.front();assert(rows<=16);
        }else if constexpr(!immediate)rows=1;
    }
    template<u T>inline void move(u dest,wide v){
        u src=v&mask,n=(v>>20)&mask;
        assert(dest>=n&&dest<=size&&src+n<=dest-n&&n>8);
        b*x=line()-dest;const b*y=line()-src-n;
        if constexpr(T<6){
            constexpr u A=std::array<u,6>{8,16,32,64,96,128}[T],B=T<2?A:32;
            assert(n>=A&&n>=B&&n<=A+B);
            std::memcpy(x,y,A);std::memcpy(x+n-B,y+n-B,B);
        }else std::memcpy(x,y,n);
    }
    template<u T>void run(u k){
        auto&z=bank[k];
        if constexpr(linked){
            auto cur=z.link;
            for(;;){
                u hits=0;
                for(auto&dest:cur)if(dest){
                    wide t;
                    std::memcpy(&t,line()-dest,8);
                    move<T>(dest,t);
                    dest=t>>40;hits|=dest;
                }
                if(!hits)break;
            }
        }else if constexpr(graded){
            for(auto it=z.rbegin();it!=z.rend();++it)move<T>(*it>>40,*it);
        }else for(auto v:z)move<T>(v>>40,v);
    }
    void deliver(){
        if constexpr(!immediate){
            for(u r=0;r<types*rows;r+=types){
                if constexpr(types==1)run<7>(r);
                else{
                    run<0>(r);run<1>(r+1);run<2>(r+2);run<3>(r+3);
                    run<4>(r+4);run<5>(r+5);run<6>(r+6);
                }
            }
        }
    }
    wide held()const{
        wide bytes=sizeof(*this)+seg.capacity()*sizeof(Stub);
        if constexpr(graded)bytes+=stack.capacity();
        if constexpr(!immediate&&!linked)for(auto&v:bank)bytes+=8*v.capacity();
        return bytes;
    }
};
}
