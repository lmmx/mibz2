#pragma once
#include "switches.hpp"
#include "reconnect.hpp"
namespace switches{
// Invert multiplication by x^8 (poly has constant term one).
struct Back{
    std::array<std::array<u,32>,32> powers;
    Back(){
        for(u j=0;j<32;j++){
            u x=1u<<j;
            for(u k=0;k<8;k++){u b=x&1;x=((x^((0u-b)&poly))>>1)|(b<<31);}
            assert(feed(x,0)==(1u<<j));powers[0][j]=x;
        }
        for(u k=1;k<32;k++)for(u j=0;j<32;j++)
            powers[k][j]=weighted::Shifter::apply(powers[k-1],powers[k-1][j]);
    }
    u apply(u x,u n)const{
        while(n){x=weighted::Shifter::apply(powers[std::countr_zero(n)],x);n&=n-1;}
        return x;
    }
};
inline const Back retreat{};
struct Switch{u lo,hi,slot;};
struct Candidate{
    u syndrome,bits,tail;
    bool operator<(const Candidate&c)const{return syndrome!=c.syndrome?syndrome<c.syndrome:bits<c.bits;}
};
struct Solutions{
    Tape chosen;
    V<Candidate> valid;
    V<Action> act;
    std::array<u,42> destinations{},span{},offset{};
    std::array<std::array<u,2>,21> pair{};
    // Inside interval [a,b) is an atom for outside. Its two ends may
    // meet unrelated cuts, both internal and external. Keep exact node
    // order when evaluating an inside assignment.
    void test(const Lap&l,const V<Switch>&selected,u a,u b,bool outer){
        u m=selected.size(),n=2*m,L=outer?0:a,R=outer?u(l.decoded.size()):b;
        assert(m<=21&&L<=a&&b<=R&&a<b);
        valid.clear();chosen.clear();act.resize(n);
        Tape pos;
        for(auto&v:selected){chosen.push_back(v.slot);pos.push_back(v.lo);pos.push_back(v.hi);}
        std::sort(pos.begin(),pos.end());
        assert(std::adjacent_find(pos.begin(),pos.end())==pos.end());
        for(u j=0;j<m;j++){
            auto idx=[&](u x){return u(std::lower_bound(pos.begin(),pos.end(),x)-pos.begin());};
            pair[j]={idx(selected[j].lo),idx(selected[j].hi)};
        }
        pos.push_back(R);
        for(u j=0;j<n;j++){
            destinations[j]=j;
            span[j]=pos[j+1]-pos[j];
            offset[j]=outer&&pos[j]<=a&&b<=pos[j+1]?b-pos[j]:0;
            act[j].setup(span[j],l.prefix[pos[j]],l.prefix[pos[j+1]]);
        }
        u right=l.prefix[R],first=l.prefix[pos[0]];
        for(u i=0;i<(1u<<m);i++){
            if(i){
                auto&v=pair[std::countr_zero(i)];
                std::swap(destinations[v[0]],destinations[v[1]]);
            }
            if(i&1)continue; // Gray code has odd parity
            u x=0,steps=0;
            while(x<n){steps++;x=destinations[x]+1;}
            if(steps!=n)continue;
            u crc=first;
            u done=pos[0],end=pos[0]>=b?b:0;
            x=0;
            while(x<n){
                u k=destinations[x];x=k+1;
                if(offset[k])end=done+offset[k];
                done+=span[k];
                crc=act[k].apply(crc);
            }
            assert(done==R);
            u delta=crc^right,tail=0;
            if(outer){
                assert(end&&end<=R);tail=R-end;
                delta=retreat.apply(delta,tail);
            }
            if(!i)assert(!delta&&(!outer||tail==R-b));
            valid.push_back({delta,i^(i>>1),tail});
        }
        std::sort(valid.begin(),valid.end());
    }
    void append(Tape&answer,u bits)const{
        for(u i=0;i<chosen.size();i++)if(bits>>i&1)answer.push_back(chosen[i]);
    }
};
struct Search{
    struct Division{
        u score,a,b;
        bool operator<(const Division&c)const{
            if(score!=c.score)return score>c.score;
            if(a!=c.a)return a<c.a;
            return b<c.b;
        }
    };
    V<Switch> pairs,inner,outer;
    V<Division> tests;
    Solutions inside,outside;
    Tape solution;
    u matches=0,attempts=0,mid1=0,mid2=0,best=0,a=0,b=0,tail=0;
    wide profiles=0,successes=0;
    void init(const Hidden&h,const Lap&l){
        matches=attempts=mid1=mid2=best=a=b=tail=0;profiles=successes=0;
        solution.clear();pairs.clear();tests.clear();Tape pos;
        for(u i=h.pairs.size();i;){
            u x=h.pairs[--i].x,lo=l.before[x],hi=l.before[x+1];
            if(lo>hi)std::swap(lo,hi);
            assert(lo&&lo<hi&&hi<l.decoded.size());
            pairs.push_back({lo,hi,i});pos.push_back(lo);pos.push_back(hi);
        }
        std::sort(pos.begin(),pos.end());
        assert(std::adjacent_find(pos.begin(),pos.end())==pos.end());
        u mid=l.decoded.size()/2;
        for(auto&v:pairs){mid1+=v.hi<mid;mid2+=v.lo>=mid;}
        tests.push_back({std::min(mid1,mid2),0,mid});
        // Both halves contain exactly m of the 2m endpoints; numbers
        // of wholly internal and wholly external switches coincide.
        for(u j=0;j<pairs.size();j++){
            u x=j?pos[j]:0,y=pos[j+pairs.size()],n=0;
            for(auto&v:pairs)n+=x<=v.lo&&v.hi<y;
            tests.push_back({n,x,y});
            best=std::max(best,n);
        }
        std::sort(tests.begin()+1,tests.end());
    }
    bool trial(const Lap&l,Division d,u limit,u offset){
        a=d.a;b=d.b;inner.clear();outer.clear();++attempts;
        for(u j=0;j<pairs.size();j++){
            auto v=pairs[(j+offset)%pairs.size()];
            if(inner.size()<limit&&a<=v.lo&&v.hi<b)inner.push_back(v);
            if(outer.size()<limit&&(v.lo<a||v.lo>=b)&&(v.hi<a||v.hi>=b))outer.push_back(v);
        }
        inside.test(l,inner,a,b,false);outside.test(l,outer,a,b,true);
        profiles+=(1u<<inner.size())+(1u<<outer.size());
        successes+=inside.valid.size()+outside.valid.size();
        auto j=outside.valid.begin();
        u grade=0;
        for(auto&v:inside.valid){
            while(j!=outside.valid.end()&&j->syndrome<v.syndrome)j++;
            for(auto k=j;k!=outside.valid.end()&&k->syndrome==v.syndrome;k++){
                if(!v.bits&&!k->bits)continue;
                matches++;
                Tape q;inside.append(q,v.bits);outside.append(q,k->bits);
                u shift=u(l.decoded.size())-b;
                u gain=std::max(shift,k->tail)-std::min(shift,k->tail);
                if(solution.empty()||gain>grade){
                    grade=gain;solution=q;tail=k->tail;
                }
            }
        }
        std::sort(solution.begin(),solution.end());return !solution.empty();
    }
    void run(const Lap&l){
        for(u i=0;i<tests.size()&&i<10;i++){
            if(trial(l,tests[i],21,i<2?0:(17*(i-1))%pairs.size()))return;
        }
    }
};
}
