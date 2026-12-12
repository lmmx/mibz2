#pragma once
#include "late.hpp"
namespace sail{
using namespace late;
struct Bits{
    std::array<u,3> a{};
    void set(const Bytes&v){
        a.fill(0);assert(v.size()<=96);
        for(u k=0;k<v.size();k++)a[k>>5]|=u(v[k])<<(k&31);
    }
    u get(u k)const{return (a[k>>5]>>(k&31))&1;}
};
struct Joint{
    struct End{u op,tail;};
    static_assert(sizeof(End)==8);
    Frozen t;
    V<End> e;
    u pivot=0;
    // Absolute command ends, and cursor ends in the high bits.
    // In the low ten bits, successor SLOT before the switches.
    // e[0] is a zero sentinel. Physical order is by starting row.
    u next(u code,const Bits&side)const{
        u s=code&1023;
        if(!s)return 0;
        u k=(s-1)>>1;
        return ((s-1)^side.get(k))+1;
    }
    u physical(u slot)const{
        return !slot?pivot:slot-1+u(slot>pivot);
    }
    u bytes()const{return 4+8*e.size()+12;}
    template<bool Check=true>
    u write(Bytes&v,const Bits&side)const{
        v.resize(t.n+32);
        u i=0,step=0,slot=0;
        int growth=0;
        do{
            u j=physical(slot);
            auto left=e[j],end=e[j+1];
            u start=left.op;
            auto burst=[&](u stop){
                for(;start<stop;start++){
                    auto cmd=t.ops[start];
                    if constexpr(Check){
                        assert((cmd&63)&&(cmd&63)<=32&&i+32<=v.size()&&(cmd>>6)+32<=t.pool.size());
                    }
                    std::memcpy(v.data()+i,t.pool.data()+(cmd>>6),32);i+=cmd&63;
                }
            };
            for(u k=left.tail>>10;k<(end.tail>>10);k++){
                auto mark=t.marks[k];
                if constexpr(Check)assert(mark.stop>=start&&mark.stop<=end.op&&mark.at<t.pool.size());
                burst(mark.stop);
                if constexpr(Check)assert(i);
                b a=v[i-1],count=t.pool[mark.at];growth+=int(count)-1;
                u n=int(t.n)+growth+32;
                if(v.size()<n)v.resize(n);
                std::memset(v.data()+i,a,count);i+=count;
            }
            burst(end.op);slot=next(end.tail,side);
            step++;if constexpr(Check)assert(step<e.size());
        }while(slot);
        if constexpr(Check)assert(step+1==e.size()&&int(i)==int(t.n)+growth);
        v.resize(i);return i;
    }
};
struct Draft{
    struct Section{u x,first,past,slot,next;};
    V<Section> seq;
    Bytes raw,thick;
    void build(const Front&alpha,u p,const Tape&known,const V<Pair>&pairs){
        Bytes l;column(alpha,known,l);
        Basis basis;basis.build(l,known);Bytes wide=colour(l);
        Tape starts{p},go(l.size());
        for(auto&q:pairs){
            assert(!q.get(known)&&basis.where[q.j]==q.x);
            assert(!wide[q.x]&&!wide[q.x+1]);
            starts.push_back(q.x);starts.push_back(q.x+1);
        }
        u n=l.size();
        for(u x=0;x<n;x++)go[basis.lf[x]]=x;
        for(u k=0;k<starts.size();k++)go[basis.lf[starts[k]]]=n+k;
        Tape order(starts.size());std::iota(order.begin(),order.end(),0);
        std::sort(order.begin(),order.end(),[&](u i,u j){return starts[i]<starts[j];});
        seq.clear();raw.clear();thick.clear();
        for(u k:order){
            u x=starts[k],first=raw.size();
            do{
                assert(raw.size()<n);
                raw.push_back(basis.f[x]);
                x=go[x];thick.push_back(wide[x<n?x:starts[x-n]]);
            }while(x<n);
            seq.push_back({starts[k],first,u(raw.size()),k,x-n});
        }
        assert(raw.size()==n);
    }
    void compile(Joint&m,Collector&c)const{
        c.start(m.t);m.e.clear();m.e.push_back({0,0});
        for(auto&q:seq){
            if(!q.slot)m.pivot=m.e.size()-1;
            c.one(m.t,raw,thick,q.first,q.past);
            assert(m.t.marks.size()<1u<<22&&q.next<1024);
            m.e.push_back({u(m.t.ops.size()),(u(m.t.marks.size())<<10)|q.next});
        }
        c.done(m.t);
    }
    void align(const Block&z,const Lap&l,const Joint&m,const Bits&v)const{
        Bytes w=colour(z.l);
        u k=0,pos=0;
        for(u j=0;j<seq.size();j++){
            auto&q=seq[m.physical(k)];
            assert(q.slot==k&&l.when[q.x]==pos);
            u x=q.x;
            for(u i=q.first;i<q.past;i++){
                x=l.psi[x];assert(l.raw[pos++]==raw[i]&&w[x]==thick[i]);
            }
            k=m.next(q.next,v);
            assert(seq[m.physical(k)].x==x);
        }
        assert(!k&&pos==z.n);
    }
};
// Logical literal costs before counts, checked for any chunk length.
struct Profile{
    V<u> gaps;
    u split=0,mark=0,affected=0,wide=0,counts=0;
    void sum(const Bytes&thick,const Bytes&raw,const V<u>&cuts){
        u n=raw.size(),from=0;gaps.clear();
        split=mark=affected=wide=counts=0;
        auto add=[&](u a,u b,bool lit){
            if(a==b)return;
            auto hit=std::upper_bound(cuts.begin(),cuts.end(),a);
            auto end=std::lower_bound(cuts.begin(),cuts.end(),b);
            u k=end-hit;
            if(lit){gaps.push_back(b-a);split+=k;}
            else{assert(!k);wide+=(b-a+31)/32;}
        };
        // Iterating gaps for the count bound uses true marked positions,
        // allowing the quartet itself to begin in a wide piece.
        auto alarms=Collector::counts(raw,0,n);counts=alarms.size();
        auto gap=[&](u a,u b){
            if(a>=b)return;
            if(std::upper_bound(cuts.begin(),cuts.end(),a)!=std::lower_bound(cuts.begin(),cuts.end(),b)){
                mark+=std::lower_bound(alarms.begin(),alarms.end(),b)-std::lower_bound(alarms.begin(),alarms.end(),a);
                affected+=b-a;
            }
            add(a,b,true);
        };
        for(u i=0;i<n;){
            if(!thick[i]){i++;continue;}
            u j=i++;
            while(i<n&&thick[i])i++;
            if(i-j>=8){gap(from,j);add(j,i,false);from=i;}
        }
        gap(from,n);
    }
    u ins(u width)const{
        u p=0;for(auto x:gaps)p+=(x+width-1)/width;
        return p;
    }
};
}
