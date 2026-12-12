#pragma once
#include "signature.hpp"
namespace domains{
using namespace signature;
// Constraints only on variable positions. x is still the original
// identity of a vertex, not its final location.
struct Row{
    u slots=0,at[16]{},shift=0;
    PathKey key[16];
    u before[16]{},siblings[16]{};
};
struct Choices{
    struct Step{u unresolved=0,groups=0,volume=0;};
    V<Row> row;
    V<u> bits,after;
    V<Step> trace;
    bool conflict=false;
    void prepare(const Square&s){
        bits.resize(s.id.size());after.resize(s.id.size());row.clear();
        for(auto&g:s.groups){
            row.emplace_back();auto&q=row.back();q.shift=g.start&15;
            q.slots=((1u<<g.width)-1)<<q.shift;
            auto f=g.digit;
            u r[16];std::iota(r,r+g.width,0u);
            Square::permute(r,g.width,f);
            for(u l=0;l<g.width;l++){
                bits[g.start+l]=q.slots;
                q.key[l]=s.path(g.start+l);
                q.at[r[l]]=1u<<(l+q.shift);
            }
            for(u l=0;l<g.width;l++){
                auto x=q.key[l];
                int a=s.owner[x.target];
                for(u k=0;k<g.width;k++)if(k!=l){
                    auto y=q.key[k];
                    assert(x!=y);
                    if(x.shape==y.shape&&x.depth==y.depth&&a>=0&&a==s.owner[y.target])
                        q.siblings[l]|=1u<<k;
                    else q.before[l]+=y<x;
                }
            }
        }
    }
    Step check(const Square&s)const{
        Step t;
        for(u i=0;i<row.size();i++){
            auto&g=s.groups[i];bool pending=false;
            for(u l=0;l<g.width;l++){
                auto z=bits[g.start+l];auto n=std::popcount(z);
                if(n!=1){pending=true;t.unresolved++;}t.volume+=n;
            }
            t.groups+=pending;
        }
        return t;
    }
    // strength 0 needs singleton positions for a comparison.
    // strength 1 only needs the two position sets to be separated.
    // strength 2 conditions on each possible position of the target.
    u restrict(const Row&q,u i,u strength)const{
        auto m=q.siblings[i],b=q.before[i];
        if(!m)return q.at[b];
        auto a=bits[q.key[i].target];
        u answer=0;
        while(a){
            auto pos=strength==2?(a&-a):a;
            a-=pos;
            u lo=b,hi=b;
            for(auto left=m;left;left&=left-1){
                auto x=bits[q.key[std::countr_zero(left)].target];
                if(strength==0&&!(std::has_single_bit(x)&&std::has_single_bit(pos)))hi++;
                else{
                    auto less=std::bit_floor(pos)-1,more=~(((pos&-pos)<<1)-1);
                    if(!(x&more)&&!(x&less)){lo=1;hi=0;break;}
                    if(!(x&more))lo++;
                    if(x&less)hi++;
                }
            }
            for(auto r=lo;r<=hi;r++)answer|=q.at[r];
        }
        return answer;
    }
    void run(const Square&s,u strength){
        prepare(s);trace.clear();conflict=false;
        trace.push_back(check(s));
        while(trace.back().unresolved){
            u bad=0;
            for(u i=0;i<row.size();i++){
                auto&g=s.groups[i];auto&q=row[i];u fixed=0,all=0;
                for(u j=0;j<g.width;j++){
                    u x=g.start+j;
                    auto z=after[x]=bits[x]&restrict(q,j,strength);
                    if(!z)bad++;
                    if(std::has_single_bit(z)){
                        bad+=bool(fixed&z);fixed|=z;
                    }
                    all|=z;
                }
                if(all!=q.slots)bad++;
            }
            bits.swap(after);
            auto stats=check(s);
            if(bad){conflict=true;trace.push_back(stats);break;}
            if(stats.volume==trace.back().volume)break;
            assert(stats.volume<trace.back().volume);
            trace.push_back(stats);
        }
    }
    void witness(Square&s)const{
        assert(!conflict&&!trace.back().unresolved);
        for(auto&g:s.groups)for(u j=0;j<g.width;j++){
            u x=g.start+j;
            s.id[x]=(x&~15u)+std::countr_zero(bits[x]);
        }
        auto ref=s.id;
        for(u i=0;i<s.groups.size();i++)s.assign(i,ref);
        assert(ref==s.id);
    }
    void includes(const Square&s)const{
        assert(!conflict);
        for(auto&g:s.groups)for(u j=0;j<g.width;j++){
            u x=g.start+j;
            assert(bits[x]&(1u<<(s.id[x]&15)));
        }
    }
};
}
