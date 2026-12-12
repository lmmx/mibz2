#pragma once
#include "joined.hpp"
namespace arising{
using namespace joined;
using Buckets=std::array<V<wide>,7>;
constexpr u mask=(1u<<20)-1;
enum Mode{Save,Group,Write};
inline u group(u n){return n<32?u(n>=16):std::min(6u,1+n/32);}
template<Mode M>struct State{
    Bytes loan,seed;
    V<u> gaps;
    Buckets bucket;
    V<Stub> seg;
    u size=0,left=0,top=0,used=0,stray=0,narrow=0,grown=0,fresh=0,requests=0;
    // 32 bytes at the low end for fresh placement. No user data in
    // the eight-byte high guard. One buffer per worker, as in CI.
    static constexpr u pad=32,tail=8;
    u address(u h,u n)const{
        assert(h+n<=size&&n>8);
        return (size-h-n)|(n<<20);
    }
    void reset(u n,u ports){
        assert(n<=mask);
        size=left=top=n;used=stray=narrow=grown=fresh=requests=0;
        for(auto&v:bucket)v.clear();
        gaps.clear();seg.assign(ports,{});
        if constexpr(M!=Save)loan.resize(pad+n+tail);
        else if(seed.empty())seed.resize(pad+tail+512);
    }
    b* at(){return loan.data()+pad;}
    b* back(){return seed.data()+(seed.size()-tail-used);}
    void grow(u n){
        if(seed.size()<pad+tail+used+n){
            Bytes dst(std::max(seed.size()*2,std::size_t(pad+tail+used+n)));
            std::memcpy(dst.data()+dst.size()-tail-used,back(),used);
            grown+=used;
            seed.swap(dst);
        }
    }
    b* take(u n){
        assert(n<=left);
        left-=n;fresh+=n;
        if constexpr(M==Save){
            grow(n);used+=n;
            return back();
        }else return at()+left;
    }
    void add(b a,u n){
        if(n==1)*take(n)=a;
        else if(n)std::memset(take(n),a,n);
    }
    wide recent(u n){
        if(!n)return 0;
        assert(n<=8&&n<=top-left);
        wide v;
        if constexpr(M==Save)std::memcpy(&v,back(),8);
        else std::memcpy(&v,at()+left,8);
        return __builtin_bswap64(v)>>((8-n)*8);
    }
    void gap(){
        if constexpr(M==Save){
            while(top!=left){
                assert(top>left);
                u n=std::min(pad,top-left);
                gaps.push_back((top<<6)|n);top-=n;
            }
        }
    }
    void request(wide w,u n){
        assert(left>=n);
        if(n<=8){
            if(!n)return;
            // Extra stores go into unclaimed space only.
            auto r=__builtin_bswap64(w);
            std::memcpy(take(n)+n-8,&r,8);
            stray+=8-n;narrow++;return;
        }
        u src=u(w>>32)&mask;
        assert(src+n<=size&&left<=src&&u(w>>52)==(n&4095));
        gap();
        left-=n;top=left;
        if constexpr(M==Write)std::memcpy(at()+left,at()+src,n);
        else bucket[group(n)].push_back(src|(wide(left)<<20)|(wide(n)<<40));
        requests++;
    }
    void done(){
        assert(!left);
        gap();
        if constexpr(M==Save)assert(used==fresh);
    }
    template<u K,u A,u B>void small(){
        for(auto x:bucket[K]){
            u src=x&mask,dst=u(x>>20)&mask,n=x>>40;
            assert(n>=A&&n>=B&&n<=A+B&&dst+n<=src&&src+n<=size);
            b*p=at();
            std::memcpy(p+dst,p+src,A);
            std::memcpy(p+dst+n-B,p+src+n-B,B);
        }
    }
    void deliver(){
        if constexpr(M==Save){
            loan.resize(pad+size+tail);
            auto*end=back()+used;
            for(u code:gaps){
                u high=code>>6;
                std::memcpy(at()+high-pad,end-pad,pad);
                end-=code&63;
            }
            assert(end==back());
        }
        if constexpr(M!=Write){
            small<0,8,8>();small<1,16,16>();small<2,32,32>();
            small<3,64,32>();small<4,96,32>();small<5,128,32>();
            for(auto x:bucket[6]){
                u src=x&mask,dst=u(x>>20)&mask,n=x>>40;
                assert(n>=160&&dst+n<=src&&src+n<=size);
                std::memcpy(at()+dst,at()+src,n);
            }
        }
    }
    wide deferred()const{
        if constexpr(M==Write)return 0;
        return (M==Save?used+pad+4*gaps.size():0)+8*requests+4*bucket.size();
    }
    wide storage()const{
        wide z=sizeof(*this)+seed.capacity()+gaps.capacity()*4+seg.capacity()*sizeof(Stub);
        for(auto&v:bucket)z+=8*v.capacity();
        return z;
    }
};
}
