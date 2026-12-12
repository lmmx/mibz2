#pragma once
#include "joined.hpp"
namespace holes {
using namespace joined;
template<u Mode,bool Count>struct Loan {
    // 0 immediate, 1 separate, 2 linked, 3 from the untouched prefix.
    static_assert(Mode<4);
    static constexpr u cap=256,lanes=7,room=8*cap*lanes,M=(1u<<20)-1;
    V<Stub> seg;
    Bytes storage; b *out=nullptr,*end=nullptr;
    u size=0,used=0;
    std::array<u,7> head{},tail{};
    std::array<b,Mode==1?room:0> extra{};
    u pushes=0,direct=0,maxq=0,groups=0,flanes=0,hops=0,tailfl=0,curq=0,maxbytes=0,zone=0;
    static void put(b*at,wide w){std::memcpy(at,&w,8);}
    static wide get(const b*at){wide r;std::memcpy(&r,at,8);return r;}
    void reset(u n,u count){
        assert(n<=M);
        if(storage.size()<n+16)storage.resize(n+16);
        out=storage.data()+8;end=out+n;size=n;
        seg.assign(count,{});used=0;head.fill(0);tail.fill(0);
        if constexpr(Count)pushes=direct=maxq=groups=flanes=hops=tailfl=curq=maxbytes=zone=0;
    }
    // Reading a fresh interval of length n starting at reverse coordinate a.
    wide read(u a,u n)const{
        assert(1<=n&&n<=8&&a+n<=size);
        return __builtin_bswap64(get(end-a-n))>>((8-n)*8);
    }
    static u lane(u n){
        assert(n>8);return n<32?u(n>=16):std::min(6u,n/32+1);
    }
    static void move(b*d,b*s,u n){
        std::memcpy(d,s,n);
    }
    template<int K>static void fixed(b*d,b*s,u n){
        if constexpr(K<6){
            constexpr u l=K==0?8:K==1?16:32;
            constexpr u base=K<2?l:(K-1)*32;
            assert(l<=n&&base<=n&&n<=base+l);
            if constexpr(base>=128)move(d+96,s+96,32);
            if constexpr(base>=96)move(d+64,s+64,32);
            if constexpr(base>=64)move(d+32,s+32,32);
            move(d,s,l);move(d+n-l,s+n-l,l);
        }else move(d,s,n);
    }
    b*slots(u k){
        if constexpr(Mode==1)return extra.data()+8*cap*k;
        else return out+8*cap*k;
    }
    template<int K>void drain(){
        if constexpr(Count)flanes+=head[K]!=0;
        if constexpr(Mode==2){
            // The next chronological member of this same grade lies at
            // a strictly larger H. Use H+1 so zero ends each list.
            for(u y=head[K];y;){
                u h=y-1;wide w=get(end-h-8);
                u n=u(w)&M,src=u(w>>20)&M;y=u(w>>40);
                assert(lane(n)==K&&h+n<=size&&src+n<=h);
                fixed<K>(end-h-n,end-src-n,n);
            }
        }else{
            b*base=slots(K);
            for(u j=0;j<head[K];++j){
                wide w=get(base+8*j);
                u h=u(w>>40),n=u(w)&M,src=u(w>>20)&M;
                assert(lane(n)==K&&h+n<=size&&src+n<=h);
                fixed<K>(end-h-n,end-src-n,n);
            }
        }
    }
    void flush(){
        if constexpr(Mode!=0){
            if(!used)return;
            if constexpr(Count){groups++;curq=0;}
            drain<0>();drain<1>();drain<2>();drain<3>();drain<4>();drain<5>();drain<6>();
            head.fill(0);used=0;
        }
    }
    void fence(u h,u n){
        if constexpr(Mode==3)if(h+n+room>size&&used){
            if constexpr(Count)tailfl++;
            flush();
        }
    }
    void add(u h,b a,u n){
        assert(h+n<=size);
        fence(h,n);
        if(n==1)end[-1-int(h)]=a;
        else if(n)std::memset(end-h-n,a,n);
    }
    void request(u h,wide w,u n){
        assert(h+n<=size);
        if(n<=8){
            if(n){fence(h,8);put(end-h-8,__builtin_bswap64(w));}
            return;
        }
        u src=u(w>>44);assert(src+n<=h);
        if constexpr(Mode==0) {
            move(end-h-n,end-src-n,n);if constexpr(Count)direct++;return;
        }else if constexpr(Mode==3){
            if(size-h-n<room){
                fence(h,n);assert(!used);
                if constexpr(Count){direct++;zone+=n;}
                move(end-h-n,end-src-n,n);return;
            }
        }
        u k=lane(n);
        wide a=(wide(src)<<20)|n;
        if constexpr(Mode==2){
            put(end-h-8,a);
            if(head[k]){
                // Patch only the three link bytes, including the zero top nibble.
                u y=h+1;
                std::memcpy(end-(tail[k]-1)-3,&y,3);
                if constexpr(Count)hops++;
            }else head[k]=h+1;
            tail[k]=h+1;
        }else{
            put(slots(k)+8*head[k]++,(wide(h)<<40)|a);
        }
        ++used;
        if constexpr(Count){pushes++;maxq=std::max(maxq,used);curq+=n;maxbytes=std::max(maxbytes,curq);}
        if(used==cap)flush();
    }
};
}
