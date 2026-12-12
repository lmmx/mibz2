#pragma once
#include "avoidance.hpp"
#include <chrono>
namespace confluent {
using namespace avoidance;
using Clock=std::chrono::steady_clock;
inline wide ticks(Clock::time_point t){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-t).count();}
struct Keep{
    V<wide> mask;
    V<u> sum;
    static wide before(u k){return (wide(1)<<k)-1;}
    void begin(u n){mask.assign((n>>6)+1,~wide(0));}
    void omit(u x,u y){
        assert(x<y);
        u lo=x>>6,hi=y>>6;
        auto l=before(x&63),r=before(y&63);
        if(lo==hi)mask[lo]&=l|~r;
        else{
            mask[lo]&=l;mask[hi]&=~r;
            std::fill(mask.begin()+lo+1,mask.begin()+hi,0);
        }
    }
    void build(){
        sum.resize(mask.size());u s=0;
        for(u i=0;i<mask.size();i++){sum[i]=s;s+=std::popcount(mask[i]);}
    }
    bool test(u x)const{return (mask[x>>6]>>(x&63))&1;}
    u rank(u x)const{return sum[x>>6]+std::popcount(mask[x>>6]&before(x&63));}
};
struct Route{
    V<u> direct,end;
    Bytes spell;
    u origin=0,skip=0;
    static constexpr u literal_mask=(1<<20)-1;
    static constexpr u terminal=1u<<31;
    static constexpr u anchor_mask=(1u<<15)-1;
    static u next(u v){return v&(v>=terminal?anchor_mask:literal_mask);}
    static u tag(u v){assert(v>=terminal);return (v^terminal)>>15;}
    static u word(u j,u y){assert(y<=anchor_mask&&j<=anchor_mask);return terminal+(j<<15)+y;}
    u letters(u v)const{return end[tag(v)+1]-end[tag(v)];}
    template<class F>void expand(F send)const{
        auto x=origin;
        for(u k=0;k<direct.size();k++){
            auto v=direct[x];
            if(v>=terminal){
                u t=tag(v),lo=end[t],hi=end[t+1];
                for(u i=lo+(k?0:skip);i<hi;i++)send(spell[i]);
            }else send(b(v>>20));
            x=next(v);
        }
        assert(x==origin);
        if(skip){
            u base=end[tag(direct[x])];
            for(u j=0;j<skip;j++)send(spell[base+j]);
        }
    }
};
struct PageTask{u rank,width,id,depth,last;};
struct Outside{u x,answer;};
struct State {
    u n=0,a=0,occ=0,steps=0,levels=0,entries=0,unary=0,unary_mass=0,branch=0;
    u unordered=0,rearrange=0,exception=0,tokens=0,pool_items=0,lit=0;
    u mixed=0,stopped=0,completed=0,dense_pieces=0,dense_skips=0,peak_tasks=0;
    u max_depth=0,init_bytes=0,reserved=0;
    wide init=0,claim=0,link=0;
};
struct Build {
    Index idx;Keep keep;
    std::array<u,256> at{},width{},position{},cursor{},counts{};
    V<u> names,tmp;
    V<b> unique;
    V<PageTask> tasks;
    V<Outside> outside;
    Bytes back;
    State work;
    u n=0,a=0,p=0,search=~0u,owner=0,dist=0;
    void prepare(const V<layers::Input>&runs,u mark,Route&dest){
        idx.set(runs);init(mark,dest);
    }
    void init(u mark,Route&dest){
        work={};n=idx.n;p=mark;a=(n+39)/40;
        search=~0u;owner=p;dist=0;
        keep.begin(n);
        names.resize(a);std::iota(names.begin(),names.end(),0u);tmp.resize(a);
        tasks.clear();tasks.push_back({0,a,0,0,0});back.clear();
        dest.direct.assign(a,0);dest.end.clear();dest.end.push_back(0);dest.spell.clear();
        dest.skip=0;outside.clear();work.n=n;work.a=a;
    }
    void group(const PageTask&g,u threshold,Route&dest){
        if(g.depth){
            assert(g.rank>=a&&g.width>threshold);
            keep.omit(g.rank,g.rank+g.width);
            back.resize(g.depth);back.back()=g.last;
            if(p>=g.rank&&p<g.rank+g.width){
                search=names[g.id+p-g.rank];dist=g.depth;
            }
        }
        work.levels++;work.occ+=g.width;
        unique.clear();
        u v=g.rank,last=g.rank+g.width,ix=idx.locate(v),i=ix;
        while(v<last){
            auto r=idx.tab[i++];auto c=r.letter();
            u next=std::min(last,r.bound());
            if(!width[c]){unique.push_back(c);at[c]=v+r.add;}
            else assert(at[c]+width[c]==v+r.add);
            width[c]+=next-v;v=next;
        }
        work.steps+=i-ix;
        bool disorder=unique.size()!=i-ix;
        u large=0,slot=g.id;
        for(u c:unique){cursor[c]=position[c]=slot;slot+=width[c];large=std::max(large,width[c]);}
        assert(slot==g.id+g.width);
        work.entries+=unique.size();work.exception+=g.width-large;
        if(unique.size()==1){work.unary++;work.unary_mass+=g.width;}
        else work.branch++;
        if(disorder){
            work.unordered++;
            work.rearrange+=g.width;
            v=g.rank;
            for(u j=ix;j<i;j++){
                auto r=idx.tab[j];auto c=r.letter();
                u next=std::min(last,r.bound());
                std::copy_n(names.begin()+g.id+(v-g.rank),next-v,tmp.begin()+cursor[c]);
                cursor[c]+=next-v;v=next;
            }
            std::copy_n(tmp.begin()+g.id,g.width,names.begin()+g.id);
        }
        for(u c:unique){
            auto from=at[c],to=from+width[c],where=position[c];width[c]=0;
            u start=std::min(to,std::max(from,a));
            u emit=to-start<=threshold?to:start;
            if(emit>from){
                u j=dest.end.size()-1;
                dest.spell.push_back(c);
                dest.spell.insert(dest.spell.end(),back.rbegin(),back.rend());
                dest.end.push_back(dest.spell.size());
                work.tokens++;work.pool_items+=g.depth+1;
                if(emit<to)work.mixed++;
                for(u x=from;x<emit;x++){
                    auto y=names[where++];
                    u answer=Route::word(j,y);
                    if(x<a){dest.direct[x]=answer;work.completed++;}
                    else {outside.push_back({x,answer});work.stopped++;}
                    if(y==search){
                        owner=x;dest.skip=g.depth+1-dist;
                        assert(dest.skip>0);search=~0u;
                    }
                }
            }
            if(to>emit)tasks.push_back({emit,to-emit,where,g.depth+1,c});
        }
    }
    void residual(const V<layers::Input>&runs,Route&dest){
        keep.build();
        auto k=keep.rank(n);dest.direct.resize(k,0);
        assert(k==a+n-work.occ&&work.completed+work.stopped==a);
        for(auto t:outside)dest.direct[keep.rank(t.x)]=t.answer;
        assert(search==~0u&&keep.test(owner));
        dest.origin=keep.rank(owner);
        counts.fill(0);
        for(auto r:runs)counts[r.letter]+=r.length;
        u acc=0;
        for(u i=0;i<counts.size();i++){cursor[i]=keep.rank(acc);acc+=counts[i];}
        u v=0,id=a;
        for(auto r:runs){
            v+=r.length;if(v<=a)continue;
            auto end=keep.rank(v);
            if(end==id)continue;
            ++work.dense_pieces;
            auto&at_pos=cursor[r.letter];
            do{
                while(dest.direct[at_pos]){
                    assert(dest.direct[at_pos]>=Route::terminal);
                    at_pos++;work.dense_skips++;
                }
                dest.direct[at_pos++]=(r.letter<<20)|id++;
            }while(id<end);
        }
        assert(id==k);work.lit=k-a;
    }
    void form(const V<layers::Input>&runs,u mark,u threshold,Route&dest){
        auto t=Clock::now();
        prepare(runs,mark,dest);
        work.init=ticks(t);
        t=Clock::now();
        while(!tasks.empty()){
            work.peak_tasks=std::max(work.peak_tasks,u(tasks.size()));
            auto task=tasks.back();tasks.pop_back();work.max_depth=std::max(work.max_depth,task.depth);
            group(task,threshold,dest);
        }
        work.claim=ticks(t);
        t=Clock::now();residual(runs,dest);work.link=ticks(t);
        work.init_bytes=4*(dest.direct.size()+dest.end.size())+dest.spell.size()+8;
        work.reserved=sizeof(*this)+sizeof(dest)+idx.tab.capacity()*8+idx.dir.capacity()*16+
            8*keep.mask.capacity()+4*keep.sum.capacity()+4*(names.capacity()+tmp.capacity())+
            unique.capacity()+back.capacity()+sizeof(PageTask)*tasks.capacity()+8*outside.capacity()+
            4*(dest.direct.capacity()+dest.end.capacity())+dest.spell.capacity();
    }
};
}
