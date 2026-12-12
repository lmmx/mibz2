#pragma once
#include "badge.hpp"
#include "proof.hpp"
namespace joined{
using namespace proof;
struct Ticket{
    static constexpr u bits=6,lens=(1u<<bits)-1,threshold=8;
    static u base(u h,u n){
        assert(n>threshold&&h<(1u<<20));
        auto v=n-threshold;
        return (h<<12)|(v<=lens?v:0);
    }
    static void save(V<u>&ops,u mask,u gap,u n){
        if((mask&lens)&&gap<64)ops.push_back(mask|(gap<<bits));
        else{
            u len=n-threshold;
            if(gap<=65535&&len<=65535){ops.push_back(mask&~4095u);ops.push_back((gap<<16)|len);}
            else{ops.push_back((mask&~4095u)|(1u<<bits));ops.push_back(gap);ops.push_back(len);}
        }
    }
};
struct Late{
    V<u> ops;
    Bytes seed;
    V<Stub> seg;
    u size=0,last=0;
    void reset(u n,u count){
        size=n;last=0;ops.clear();seed.clear();seed.resize(8,0);
        seg.assign(count,{});
    }
    u literal()const{return u(seed.size())-8;}
    void add(b a,u n){
        if(n==1)seed.push_back(a);
        else if(n)seed.insert(seed.end(),n,a);
    }
    wide recent(u n)const{
        if(!n)return 0;
        assert(n<=8&&n<=literal());
        wide v;std::memcpy(&v,seed.data()+seed.size()-8,8);return v>>((8-n)*8);
    }
    void request(wide w,u n){
        if(n<=8){
            auto end=seed.size();
            seed.resize(end+8);
            std::memcpy(seed.data()+end,&w,8);seed.resize(end+n);
        }else{
            auto count=literal();
            Ticket::save(ops,u(w>>32),count-last,n);last=count;
        }
    }
    void check(const Program&old)const{
        assert(old.size==size&&old.seg.size()==seg.size());
        for(u i=0;i<seg.size();i++){
            auto a=seg[i],b=old.seg[i];assert(a.next==b.next&&a.at==b.at&&a.n==b.n);
        }
        Bytes data(8);V<u> words;
        u first=0,pos=0,last=0;
        auto till=[&](u high){
            while(first<high){
                u m=1;
                if(pos<old.marks.size()&&(old.marks[pos]>>8)==first)m=old.marks[pos++]&255;
                data.insert(data.end(),m,old.fresh[first++]);
            }
        };
        for(auto v:old.clones){
            till(v>>40);
            u h=u(v>>20)&Program::mask,n=v&Program::mask;
            u count=data.size()-8;
            Ticket::save(words,Ticket::base(h,n),count-last,n);last=count;
        }
        till(old.fresh.size());
        assert(pos==old.marks.size()&&seed==data&&ops==words);
    }
    void render(Bytes&out)const{
        out.resize(size);u left=size,i=8,k=0;
        auto till=[&](u end){
            assert(i<=end&&end<=seed.size()&&end-i<=left);
            while(i<end)out[--left]=seed[i++];
        };
        while(k<ops.size()){
            u v=ops[k++],n=v&63,gap=(v>>6)&63,h=v>>12;
            if(!n){
                if(!gap){auto x=ops.at(k++);gap=x>>16;n=x&65535;}
                else{gap=ops.at(k++);n=ops.at(k++);}
            }
            n+=8;till(i+gap);
            assert(h+n<=size-left&&left>=n);left-=n;
            std::memcpy(out.data()+left,out.data()+size-h-n,n);
        }
        till(seed.size());assert(!left);
    }
    wide bytes()const{return 4+ops.size()*4+seed.size()+seg.size()*12;}
    wide held()const{return sizeof(Late)+ops.capacity()*4+seed.capacity()+seg.capacity()*12;}
};
template<bool Joint,class Policy=Late>struct Compiler{
    using C=lift::Channels<1>;
    using Stripe=Encode::Stripe;
    Encode env;Policy late;
    V<Reg> frames;V<u> proof;
    C::States s;u h=0,recovered=0,folded=0,issued=0;
    const C&t=lift::table<1>;
    void init(const Input&in,const Segments&g,const Weigh&w,const V<Pair>&pairs){
        env.arrange(in,g,w,pairs,false);
        assert(!env.output.capacity()&&w.valid&&w.exact<(1u<<20));
        frames.clear();proof.resize(env.order.size());late.reset(w.exact,proof.size());s={};
        h=recovered=folded=issued=0;
    }
    void issue(const Stripe&v){
        assert(h+v.times<=late.size&&env.c.paid<env.n);
        env.c.fresh++;env.c.lit+=v.times;env.c.paid++;
        t.letter(s,h,v.a,v.times);late.add(v.a,v.times);h+=v.times;
    }
    // Positive mass makes a wide record closed, including a word
    // whose whole 64-bit spelling equals a reserved encoding.
    void close(Stripe&v,u origin,Poly before){
        if constexpr(requires{late.seal(v.length);})late.seal(v.length);
        wide w;
        if(v.length<=8){
            w=late.recent(v.length);recovered++;
        }else{
            auto diff=plus(s.z[0],before);
            if constexpr(Joint){
                u tag;
                if constexpr(requires{late.address(origin,v.length);})tag=late.address(origin,v.length);
                else tag=Ticket::base(origin,v.length);
                w=badge::normal(diff,origin,tag);
            }
            else w=wide(origin)<<32|t.norm({{diff}},origin)[0];
            folded++;
        }
        v.cut=u(w);v.donor=u(w>>32);
    }
    void request(const Stripe&v){
        assert(v.mass>0&&v.mass!=inf);
        wide w=(wide(v.donor)<<32)|v.cut;
        if constexpr(Joint){
            s.z[0]=plus(s.z[0],badge::place(w,h));
            late.request(w,v.length);
        }else if(v.length<=8){
            s.z[0]=plus(s.z[0],badge::place(w,h));
            late.request(w,v.length);
        }else{
            s.z[0]=plus(s.z[0],badge::place(v.cut,h));
            late.request(wide(Ticket::base(v.donor,v.length))<<32,v.length);
        }
        if(v.length>8)issued++;
        h+=v.length;
    }
    void walk(u tail){
        auto&q=env.p[env.leaves[tail]];
        auto&open=env.open;auto&c=env.c;
        u top=h,paid=c.paid;auto start=s;
        assert(q.cut==tail&&open.empty()&&frames.empty());
        issue(q);u x=q.to,width=1;
        for(;;){
            u k=env.find(x);auto&v=env.p[k];u off=x-v.from;assert(off<v.width);
            if(v.width-off<width){
                auto a=open.back();open.pop_back();auto&p=env.p[a.id];
                assert(p.mass==inf&&a.top<=h&&a.paid<c.paid);
                p.length=h-a.top;p.mass=c.paid-a.paid;p.to=x;
                close(p,a.top,frames.back().v);frames.pop_back();
                width=open.empty()?1:env.p[open.back().id].width;
                x+=a.delta;continue;
            }
            if(v.width==1&&v.cut!=inf){
                assert(env.slots[v.cut].at==inf&&open.empty());
                env.slots[v.cut]={late.size-h,h-top,tail,c.paid-paid,0};
                late.seg[v.cut]={late.size-h,h-top,tail};
                proof[v.cut]=t.norm(C::diff(s,start),top)[0];return;
            }
            assert(v.mass!=inf);
            if(v.mass){
                assert(h+v.length<=late.size&&c.paid+v.mass<=env.n);
                c.cloned++;c.bytes+=v.length;c.zero+=!v.length;c.paid+=v.mass;
                request(v);x=v.to+off;
            }else{
                if(v.width>width){
                    width=v.width;v.mass=inf;open.push_back({k,off,h,c.paid});c.frames++;
                    if constexpr(requires{late.enter();})late.enter();
                    frames.push_back({s.z[0]});c.depth=std::max(c.depth,u(open.size()));
                }
                issue(v);x=v.to;
            }
        }
    }
    void build(bool rev){
        for(u j=0;j<env.order.size();j++)walk(env.order[rev?env.order.size()-1-j:j].second);
        assert(h==late.size&&env.c.paid==env.n&&env.c.lit+env.c.bytes==h&&env.open.empty());
        assert(recovered+folded==env.c.frames&&!env.output.capacity());
    }
    bool verify(const Bytes&side,u crc)const{
        assert(1+2*side.size()==proof.size());
        if(side.empty())return t.end(s,h)==crc;
        u k=0,left=h;C::States joined{};
        for(u j=0;j<proof.size();j++){
            if(j&&!k)return false;
            auto&v=late.seg[k];if(v.n>left)return false;
            left-=v.n;t.add(joined,left,{proof[k]});k=Verify::apply(v.next,side);
        }
        return !k&&!left&&t.end(joined,h)==crc;
    }
    void audit(const Early<2>&direct)const{
        auto&ref=direct.env;assert(env.p.size()==ref.p.size());
        u k=0;
        for(auto&v:env.p){
            auto&p=ref.p[k++];
            assert((v.mass!=0)==(p.donor!=inf));
            if(!v.mass)continue;
            assert(v.length==p.length&&v.to==p.to&&v.mass==p.mass);
            auto check=direct.get(p);
            wide w=(wide(v.donor)<<32)|v.cut;
            if(v.length<=8){
                auto actual=lift::Channels<2>::unpack(check);
                assert(!std::memcmp(&w,actual.data(),8));
            }else{
                if constexpr(Joint)assert(v.donor==Ticket::base(p.donor,p.length));
                else{assert(v.donor==p.donor);w=v.cut;}
                assert(finish(_mm_cvtsi64_si128(w))==lift::Channels<2>::unseeded(check));
            }
        }
        late.check(direct.books[0]);
    }
    wide bytes()const{return env.c.depth*16+4*proof.size();}
};
}
