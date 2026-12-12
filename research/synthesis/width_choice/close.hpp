#pragma once
#include "proof.hpp"
namespace local{
using namespace proof;
using C=lift::Channels<1>;
// Last four true bytes in reverse issue order, newest in high byte.
// Stale across long donors, which a short frame cannot contain.
struct Suffix{
    u z=0;
    void feed(wide w,u l){
        if(l>=4)z=u(w>>(8*(l-4)));
        else if(l)z=(z>>(8*l))|(u(w)<<(32-8*l));
    }
    void add(b a,u l){
        if(l==1)z=(z>>8)|(u(a)<<24);
        else if(l>=4)z=u(a)*0x01010101u;
        else if(l)z=(z>>(8*l))|((u(a)*0x01010101u)<<(32-8*l));
    }
    wide recover(u r,u l)const{
        assert(l<=8);
        if(l<=4)return r;
        u hi=z>>(8*(8-l));
        return wide(r^finish(value(hi)))|(wide(hi)<<32);
    }
};
// Diagnostics track original endpoints, never supplied to seal or request.
struct Observer {
    V<std::pair<u,u>> origins;
    u def[18]{},use[18]{},sentinel=0;
    void closed(u i,u q,u l){origins.emplace_back(i,q);def[std::min(l,17u)]++;}
};
template<u B,bool Audit>struct Reverse{
    static_assert(B==8||B==16);
    using State=C::States;
    using Stripe=Encode::Stripe;
    static constexpr u active=Encode::active;
    const C&algebra=lift::table<1>;
    Encode env;
    Program book;
    V<C::States> frames;
    V<C::Check> ends;
    C::States s;
    Suffix hist;
    Observer obs;
    u h=0,size=0;
    void init(const Input&in,const Segments&g,const Weigh&w,const V<Pair>&pairs){
        env.arrange(in,g,w,pairs,false);
        assert(!env.output.capacity()&&w.valid);
        size=w.exact;
        frames.clear();ends.resize(env.order.size());book.reset(w.exact,env.order.size());
        s={};h=0;hist={};if constexpr(Audit)obs={};
    }
    void issue(const Stripe&t){
        assert(h+t.times<=size&&env.c.paid<env.n);
        env.c.fresh++;env.c.lit+=t.times;env.c.paid++;
        algebra.letter(s,h,t.a,t.times);
        hist.add(t.a,t.times);
        if constexpr(B>8){
            if(t.times> B)book.add(t.a,t.times);
            else if(t.times==1)book.fresh.push_back(t.a);
            else book.fresh.insert(book.fresh.end(),t.times,t.a);
        }else book.add(t.a,t.times);
        h+=t.times;
    }
    static wide word(const Stripe&t){return (wide(t.donor)<<32)|t.cut;}
    void close(Stripe&t,u src,u r){
        u l=t.length;
        if(l<=8){
            auto v=hist.recover(r,l);
            t.donor=u(v>>32);
            t.cut=u(v);
            if constexpr(Audit)obs.sentinel+=t.donor==active||t.donor==inf;
        }else if(l<=B){
            assert(book.fresh.size()>=l);
            t.donor=book.fresh.size()-l;
            t.cut=r;
        }else{t.cut=r;t.donor=src;}
    }
    void request(const Stripe&t){
        u l=t.length;
        if constexpr(Audit)obs.use[std::min(l,17u)]++;
        if(l<=8){
            auto v=word(t);
            // The same actual little-endian value is the full operand.
            s.z[0]=plus(s.z[0],C::cl(algebra.weight(h),_mm_cvtsi64_si128(std::bit_cast<i64>(v))));
            hist.feed(v,l);
            auto a=std::bit_cast<std::array<b,8>>(v);
            book.fresh.insert(book.fresh.end(),a.begin(),a.begin()+l);
        }else{
            algebra.add(s,h,{t.cut});
            if(l<=B){
                assert(t.donor+l<=book.fresh.size());
                b tmp[B];
                std::memcpy(tmp,book.fresh.data()+t.donor,l);
                book.fresh.insert(book.fresh.end(),tmp,tmp+l);
            }else{
                assert(t.donor+l<=h);
                book.repeat(t.donor,l);
            }
        }
    }
