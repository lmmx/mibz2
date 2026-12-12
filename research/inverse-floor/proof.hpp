#pragma once
#include "unwritten.hpp"
#include "lift.hpp"
namespace proof{
using namespace unwritten;
template<u K,bool Multi=false>
struct Early{
    using C=lift::Channels<K>;
    using State=typename C::States;
    using Check=typename C::Check;
    using Stripe=Encode::Stripe;
    static constexpr u active=Encode::active;
    static constexpr u arms=Multi?C::max_word+1:1;
    const C&algebra=lift::table<K>;
    Encode env;
    std::array<Program,arms> books;
    V<State> frames;
    V<Check> extra,ends;
    State s;
    u h=0,size=0,tiny=0,tinybytes=0;
    void init(const Input&in,const Segments&g,const Weigh&w,const V<Pair>&pairs){
        env.arrange(in,g,w,pairs,false);
        assert(!env.output.capacity()&&w.valid);
        size=w.exact;
        frames.clear();extra.clear();ends.resize(env.order.size());
        for(auto&b:books)b.reset(w.exact,env.order.size());
        s={};h=tiny=tinybytes=0;
    }
    void issue(const Stripe&t){
        assert(h+t.times<=size&&env.c.paid<env.n);
        env.c.fresh++;env.c.lit+=t.times;env.c.paid++;
        algebra.letter(s,h,t.a,t.times);
        for(auto&b:books)b.add(t.a,t.times);
        h+=t.times;
    }
    void memo(Stripe&t,const Check&proof){
        assert(t.width>1);
        if constexpr(K==1)t.cut=proof[0];
        else{t.cut=extra.size();extra.push_back(proof);}
    }
    Check get(const Stripe&t)const{
        assert(t.width>1);
        if constexpr(K==1)return {t.cut};
        else return extra[t.cut];
    }
    void request(const Stripe&t){
        auto proof=get(t);
        algebra.add(s,h,proof);
        if(t.length<=C::max_word){
            tiny++;tinybytes+=t.length;
            auto raw=C::unpack(proof);
            for(u j=0;j<arms;j++){
                auto&b=books[j];
                if(!Multi||t.length<=j){
                    b.fresh.insert(b.fresh.end(),raw.begin(),raw.begin()+t.length);
                }else b.repeat(t.donor,t.length);
            }
        }else for(auto&b:books)b.repeat(t.donor,t.length);
    }
    void walk(u tail){
        auto&q=env.p[env.leaves[tail]];
        auto&open=env.open;auto&c=env.c;
        u top=h,paid=c.paid;State start=s;
        assert(q.cut==tail&&open.empty()&&frames.empty());
        issue(q);u x=q.to;u width=1;
        for(;;){
            u k=env.find(x);auto&t=env.p[k];u off=x-t.from;assert(off<t.width);
            if(t.width-off<width){
                assert(!open.empty());
                auto z=open.back();open.pop_back();auto&m=env.p[z.id];
                assert(m.donor==active&&z.top<=h&&z.paid<c.paid);
                m.donor=z.top;m.length=h-z.top;m.mass=c.paid-z.paid;m.to=x;
                memo(m,algebra.norm(C::diff(s,frames.back()),z.top));
                frames.pop_back();
                width=open.empty()?1:env.p[open.back().id].width;
                x+=z.delta;continue;
            }
            // On wide records the cut word becomes the residue or its index.
            if(t.width==1&&t.cut!=inf){
                assert(env.slots[t.cut].at==inf&&open.empty());
                env.slots[t.cut]={size-h,h-top,tail,c.paid-paid,0};
                for(auto&b:books)b.seg[t.cut]={size-h,h-top,tail};
                ends[t.cut]=algebra.norm(C::diff(s,start),top);
                return;
            }
            assert(t.donor!=active);
            if(t.donor!=inf){
                assert(t.donor+t.length<=h&&h+t.length<=size&&c.paid+t.mass<=env.n);
                c.cloned++;c.bytes+=t.length;c.zero+=!t.length;c.paid+=t.mass;
                request(t);h+=t.length;x=t.to+off;
            }else{
                if(t.width>width){
                    width=t.width;t.donor=active;open.push_back({k,off,h,c.paid});c.frames++;
                    frames.push_back(s);c.depth=std::max(c.depth,u(open.size()));
                }
                issue(t);x=t.to;
            }
        }
    }
    void construct(bool rev){
        for(u j=0;j<env.order.size();j++)walk(env.order[rev?env.order.size()-1-j:j].second);
        assert(h==size&&env.c.paid==env.n&&env.c.lit+env.c.bytes==h&&env.open.empty());
        assert(extra.size()==(K>1?env.c.frames:0));
        assert(!env.output.capacity());
    }
    bool verify(const Bytes&side,u crc)const{
        assert(1+2*side.size()==ends.size());
        if(side.empty())return algebra.end(s,h)==crc;
        u k=0,left=size;State combined{};
        for(u j=0;j<ends.size();j++){
            if(j&&!k)return false;
            auto&t=books[0].seg[k];if(t.n>left)return false;
            left-=t.n;algebra.add(combined,left,ends[k]);
            k=Verify::apply(t.next,side);
        }
        return !k&&!left&&algebra.end(combined,h)==crc;
    }
    void audit(const Bytes&loan)const{
        assert(loan.size()==size);
        u checked=0;
        for(auto&t:env.p)if(t.donor!=inf){
            auto c=get(t);u end=size-t.donor;
            auto expected=sliced.apply(0,loan.data()+end-t.length,t.length);
            assert(C::unseeded(c)==expected);
            if(t.length<=C::max_word){
                auto w=C::unpack(c);
                for(u i=0;i<t.length;i++)assert(w[i]==loan[end-1-i]);
            }
            checked++;
        }
        assert(checked==env.c.frames);
        for(u i=0;i<ends.size();i++){
            auto&t=books[0].seg[i];
            assert(C::unseeded(ends[i])==sliced.apply(0,loan.data()+t.at,t.n));
        }
        assert(~sliced.apply(~0u,loan.data(),size)==algebra.end(s,h));
    }
    wide bytes()const{return sizeof(Check)*(ends.size()+extra.size())+sizeof(State)*env.c.depth;}
    wide capacity()const{return sizeof(Check)*(ends.capacity()+extra.capacity())+sizeof(State)*frames.capacity();}
};
// A regular 32-bit entry stores gap, donor origin and length minus
// the short threshold. Zero code reserves a full width and gap.
// At an even larger outlier store two extra 32-bit words.
struct Small{
    V<u> data;
    u slow=0,spill=0,high=0;
    static constexpr u base=12;
    void pack(const Program&book,u threshold,u lg){
        data.clear();u last=0;slow=spill=high=0;
        auto mask=(1u<<(base-lg))-1;
        for(auto v:book.clones){
            u count=v>>40,h=u(v>>20)&Program::mask,n=v&Program::mask;
            u gap=count-last;last=count;high=std::max(high,gap);assert(n>threshold);
            auto length=n-threshold;
            if(length<=mask&&gap<(1u<<lg))data.push_back((h<<12)|(gap<<(base-lg))|length);
            else if(length<=65535&&gap<=65535){
                data.push_back(h<<12);data.push_back((gap<<16)|length);slow++;
            }else{
                data.push_back((h<<12)|(1u<<(base-lg)));data.push_back(gap);data.push_back(length);spill++;
            }
        }
        high=std::max(high,u(book.fresh.size())-last);
    }
    void check(const Program&book,u threshold,u lg)const{
        u count=0,i=0;auto mask=(1u<<(base-lg))-1;
        for(auto v:book.clones){
            auto t=data.at(i++),n=t&mask,gap=(t&4095)>>(base-lg);
            if(!n){
                if(gap){gap=data.at(i++);n=data.at(i++);}
                else{u k=data.at(i++);gap=k>>16;n=k&65535;}
            }
            count+=gap;
            assert(count==(v>>40)&&(t>>12)==(u(v>>20)&Program::mask)&&n+threshold==(v&Program::mask));
        }
        assert(i==data.size());
    }
};
}
