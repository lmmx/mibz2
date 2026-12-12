#pragma once
#include "borrow.hpp"
#include "position.hpp"
namespace unwritten{
using namespace borrow;
using namespace position;
struct Stub{u at,n,next;};
struct Program{
    Bytes fresh;
    V<u> marks;
    V<wide> clones;
    V<Stub> seg;
    u size=0;
    static constexpr u bits=20,mask=(1u<<bits)-1;
    void reset(u n,u slots){
        assert(n<=mask);size=n;seg.assign(slots,{});fresh.clear();marks.clear();clones.clear();
    }
    void add(b a,u m){
        if(m!=1)marks.push_back((u(fresh.size())<<8)|m);
        fresh.push_back(a);
    }
    void repeat(u h,u len){
        assert(h<=mask&&len<=mask&&fresh.size()<=mask);
        clones.push_back((wide(fresh.size())<<40)|(wide(h)<<20)|len);
    }
    void render(Bytes&loan)const{
        loan.resize(size);
        u left=size,i=0,j=0;
        auto till=[&](u stop){
            assert(stop<=fresh.size()&&i<=stop);
            while(i<stop){
                u k=j<marks.size()?std::min(marks[j]>>8,stop):stop;
                assert(k>=i&&k-i<=left);
                while(i<k)loan[--left]=fresh[i++];
                if(i<stop){
                    u n=b(marks[j++]);assert(left>=n);left-=n;
                    if(n)std::memset(loan.data()+left,fresh[i],n);
                    i++;
                }
            }
        };
        for(auto v:clones){
            u n=v&mask,a=u(v>>20)&mask;
            till(v>>40);
            assert(left>=n&&size-left>=a+n);
            left-=n;
            if(n)std::memcpy(loan.data()+left,loan.data()+size-a-n,n);
        }
        till(fresh.size());assert(!left&&marks.size()==j);
    }
    wide bytes()const{return fresh.size()+4*marks.size()+8*clones.size()+sizeof(Stub)*seg.size()+4;}
    wide retained()const{return fresh.capacity()+4*marks.capacity()+8*clones.capacity()+sizeof(Stub)*seg.capacity()+sizeof(Program);}
};
struct Verify{
    Encode env;
    Program book;
    V<Reg> receipts,frames,ports;
    V<u> origins;
    Poly s;
    u h=0;
    using Stripe=Encode::Stripe;
    static constexpr u active=Encode::active;
    void init(const Input&in,const Segments&g,const Weigh&w,const V<Pair>&pairs){
        env.arrange(in,g,w,pairs,false);
        assert(!env.output.capacity()&&w.valid);
        receipts.clear();frames.clear();origins.clear();ports.resize(env.order.size());
        book.reset(w.exact,env.order.size());s=zero();h=0;
    }
    void issue(const Stripe&t){
        assert(h+t.times<=book.size&&env.c.paid<env.n);
        env.c.fresh++;env.c.lit+=t.times;env.c.paid++;
        s=plus(s,powerbook.ink(h,t.a,t.times));
        book.add(t.a,t.times);
        h+=t.times;
    }
    void walk(u tail){
        auto&q=env.p[env.leaves[tail]];
        auto&open=env.open;auto&c=env.c;
        u top=h,paid=c.paid;Poly start=s;
        assert(q.cut==tail&&open.empty()&&frames.empty());
        issue(q);u x=q.to;
        for(;;){
            u k=env.find(x);auto&t=env.p[k];u off=x-t.from;assert(off<t.width);
            if(!open.empty()&&(t.cut!=inf||t.width-off<env.p[open.back().id].width)){
                auto z=open.back();open.pop_back();auto&m=env.p[z.id];
                assert(m.donor==active&&z.top<=h&&z.paid<c.paid);
                m.donor=receipts.size();m.length=h-z.top;m.mass=c.paid-z.paid;m.to=x;
                receipts.push_back({plus(s,frames.back().v)});
                frames.pop_back();origins.push_back(z.top);
                x+=z.delta;continue;
            }
            if(t.cut!=inf){
                assert(env.slots[t.cut].at==inf);
                // The schedule needs only the provisional placement
                // and landing. The actual residue is auxiliary and dies
                // after the eventual ordered block check.
                env.slots[t.cut]={book.size-h,h-top,tail,c.paid-paid,0};
                book.seg[t.cut]={book.size-h,h-top,tail};
                ports[t.cut]={plus(s,start)};
                return;
            }
            assert(t.donor!=active);
            if(t.donor!=inf){
                u src=origins[t.donor];
                assert(src+t.length<=h&&h+t.length<=book.size&&c.paid+t.mass<=env.n);
                c.cloned++;c.bytes+=t.length;c.zero+=!t.length;c.paid+=t.mass;
                s=plus(s,powerbook.moved(receipts[t.donor].v,h-src));
                book.repeat(src,t.length);
                h+=t.length;x=t.to+off;
            }else{
                if(t.width>1){
                    t.donor=active;open.push_back({k,off,h,c.paid});c.frames++;
                    frames.push_back({s});c.depth=std::max(c.depth,u(open.size()));
                }
                issue(t);x=t.to;
            }
        }
    }
    void construct(bool reverse){
        for(u j=0;j<env.order.size();j++)walk(env.order[reverse?env.order.size()-1-j:j].second);
        assert(h==book.size&&env.c.paid==env.n&&env.c.lit+env.c.bytes==h&&env.open.empty());
        assert(origins.size()==receipts.size()&&env.c.frames==receipts.size());
        assert(!env.output.capacity());
    }
    static u apply(u v,const Bytes&side){
        return v?(((v-1)^side[(v-1)/2])+1):0;
    }
    bool verify(const Bytes&side,u crc)const{
        assert(1+2*side.size()==ports.size());
        if(side.empty())return Factors::end(s,h)==crc;
        u k=0,left=book.size;Poly combined=zero();
        for(u j=0;j<ports.size();j++){
            if(j&&!k)return false;
            auto&t=book.seg[k];if(t.n>left)return false;
            left-=t.n;
            u old=book.size-t.at-t.n;
            combined=plus(combined,powerbook.relocate(ports[k].v,i64(left)-old));
            k=apply(t.next,side);
        }
        return !k&&!left&&Factors::end(combined,h)==crc;
    }
    void audit(const Bytes&loan)const{
        assert(loan.size()==h);
        for(auto&t:env.p)if(t.donor!=inf){
            u p=origins[t.donor],end=h-p;
            auto expected=sliced.apply(0,loan.data()+end-t.length,t.length);
            assert(finish(Factors::step(receipts[t.donor].v,-i64(p)))==expected);
        }
        for(u i=0;i<ports.size();i++){
            auto&t=book.seg[i];u p=h-t.at-t.n;
            auto expected=sliced.apply(0,loan.data()+t.at,t.n);
            assert(finish(Factors::step(ports[i].v,-i64(p)))==expected);
        }
        assert(sliced.apply(0,loan.data(),h)==finish(s));
    }
    wide additional()const{return origins.size()*4+receipts.size()*16+env.c.depth*16+ports.size()*16;}
    wide capacity()const{return origins.capacity()*4+16*(receipts.capacity()+frames.capacity()+ports.capacity());}
};
inline wide observe(const Program&q,const Bytes&v,const Bytes&side,const Bytes&oracle){
    u k=0,at=0,fill=0;
    wide sum=0,word=0;u crc=~0u;
    for(u j=0;j<q.seg.size();j++){
        auto&s=q.seg[k];
        assert(!j||k);assert(at+s.n<=oracle.size());
        const b*p=v.data()+s.at;
        assert(!std::memcmp(p,oracle.data()+at,s.n));
        crc=sliced.apply(crc,p,s.n);
        for(u i=0;i<s.n;i++){
            word|=wide(p[i])<<(8*fill++);
            if(fill==8){sum+=word;word=0;fill=0;}
        }
        at+=s.n;k=Verify::apply(s.next,side);
    }
    while(fill--){sum+=b(word);word>>=8;}
    assert(!k&&at==oracle.size()&&~crc==~sliced.apply(~0u,oracle.data(),oracle.size()));
    return sum;
}
}
