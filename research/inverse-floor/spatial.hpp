#pragma once
#include "chords.hpp"
#include "badge.hpp"
#include "reconnect.hpp"
namespace spatial{
using namespace chords;
struct Horizon{
    Partition p;
    Bytes busy;
    u cur=0,lo=0,tries=0,accept=0,skip=0,volume[2]{};
    void reset(const Block&z){
        busy.assign(z.symbol.size(),0);cur=lo=tries=accept=skip=0;
    }
    void shorten(V<u>&v){
        V<std::pair<u,u>> degree;
        for(u j:v){
            auto&q=p.group[j];u n=0;
            for(u k:v){
                auto&c=p.group[k];
                n+=(c.d<q.d&&q.d<c.e)!=(c.d<q.e&&q.e<c.e);
            }
            degree.emplace_back(inf-n,j);
        }
        std::sort(degree.begin(),degree.end());
        v.clear();
        for(auto [x,j]:degree)if(x<inf&&v.size()<Half::cap)v.push_back(j);
        std::sort(v.begin(),v.end());
    }
    bool next(const V<Choice>&all,u gap=32){
        p.reset();
        while(cur<all.size()){
            auto&c=all[cur++];
            if(c.lo<lo||!c.twist.clear(busy))continue;
            c.twist.take(busy);p.append(c);
            if(p.group.size()<40)continue;
            p.solve();if(p.score<20)continue;
            p.choose(p.score);
            if(p.score>Half::cap)for(auto&v:p.take)shorten(v);
            for(u i=0;i<2;i++)volume[i]=p.take[i].empty()?1:p.orders(i);
            tries++;
            if(std::min(volume[0],volume[1])>=65536&&wide(volume[0])*volume[1]>=1ULL<<34){
                accept++;lo=p.hi+gap;return true;
            }
            if(p.score>=40){skip++;p.reset();}
        }
        return false;
    }
};
inline u back(u delta,u tail){
    if(!tail)return delta;
    return u(badge::normal(position::value(delta),tail,0));
}
struct Book{
    static constexpr u power=19,cap=1u<<power;
    V<wide> h;
    void clear(){h.assign(cap,0);}
    static u hash(u key){return ((key*0x9e3779b9u)>>(32-power));}
    void set(u key,u value){
        u i=hash(key);
        while(h[i]&&u(h[i])!=key)i=(i+1)&(cap-1);
        h[i]=(wide(value+1)<<32)|key;
    }
    u get(u key)const{
        u i=hash(key);
        while(h[i]&&u(h[i])!=key)i=(i+1)&(cap-1);
        return (h[i]>>32)-1;
    }
};
struct Lookup{
    Family f;
    Half h;
    V<Action> action;
    Book book;
    std::array<u,2*Half::cap> span{},inside{};
    u tested[2]{},answer[2]{},moves=0;
    bool hit=false;
    template<bool Outer>void visit(const Partition&p,const Lap&l,u cap,u count){
        h.build(p.group,p.take[Outer]);f.build(h);
        u n=2*f.m;
        u R=Outer?u(l.decoded.size()):p.b;
        u first=h.times.front().first;
        action.resize(n);
        for(u j=0;j<n;j++){
            auto y=h.times[j].first,z=j+1==n?R:h.times[j+1].first;
            span[j]=z-y;
            inside[j]=Outer&&y<=p.a&&p.b<=z?p.b-y:0;
            action[j].setup(z-y,l.prefix[y],l.prefix[z]);
        }
        u zero=l.prefix[first],base=l.prefix[R];
        tested[Outer]=0;
        auto note=[&](u mask){
            u x=0,sum=zero,pos=first,end=first>=p.b?p.b:0;
            for(u j=0;j<n;j++){
                u k=mask&f.bit[x]?f.mate[x]:x;
                if constexpr(Outer){
                    if(inside[k])end=pos+inside[k];
                    pos+=span[k];
                }
                sum=action[k].apply(sum);
                x=k+1;
            }
            assert(x==n);
            tested[Outer]++;
            u delta=sum^base;
            if(!mask)assert(!delta);
            if constexpr(Outer){
                assert(pos==R&&end&&end<=R);
                u left=book.get(back(delta,R-end));
                if(left!=inf&&(mask||left)){
                    hit=true;answer[0]=left;answer[1]=mask;
                    return false;
                }
            }else book.set(delta,mask);
            return tested[Outer]<cap;
        };
        bool exhausted=f.run(note);
        if(exhausted)assert(tested[Outer]==count);
        assert(tested[Outer]<=count);
    }
    bool trial(const Horizon&q,const Lap&l,u L=130000,u M=260000){
        assert(L<Book::cap/2);
        auto&p=q.p;
        book.clear();hit=false;
        visit<false>(p,l,L,q.volume[0]);
        visit<true>(p,l,M,q.volume[1]);
        moves=tested[0]*p.take[0].size()*2+tested[1]*p.take[1].size()*2;
        return hit;
    }
    V<Twist> selected(const Partition&p)const{
        assert(hit);V<Twist> out;
        for(u side=0;side<2;side++)for(u j=0;j<p.take[side].size();j++)
            if(answer[side]>>j&1)out.push_back(p.group[p.take[side][j]].twist);
        std::sort(out.begin(),out.end(),[](const auto&a,const auto&b){return a.i<b.i;});
        return out;
    }
};
}
