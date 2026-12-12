#pragma once
#include "confluent.hpp"
#include <fstream>
namespace fitted {
using namespace confluent;
struct Linked{
    V<u> edge,ends;
    Bytes pool;
    u start=0,skip=0;
    bool operator==(const Linked&)const=default;
    void save(std::ofstream&f,u i,u n,u crc)const{
        u h[]={i,n,u(edge.size()),u(ends.size()),u(pool.size()),start,skip,crc};
        f.write((const char*)h,sizeof h);
        f.write((const char*)edge.data(),4*edge.size());
        f.write((const char*)ends.data(),4*ends.size());
        f.write((const char*)pool.data(),pool.size());assert(f);
    }
    template<class F>void emit(F send)const{
        u x=start;
        for(u i=0;i<edge.size();i++){
            u e=edge[x],j=e>>16;
            u lo=ends[j],hi=ends[j+1];
            for(u v=lo+(i?0:skip);v<hi;v++)send(pool[v]);
            x=e&65535;
        }
        assert(x==start);
        for(u i=0;i<skip;i++)send(pool[ends[edge[start]>>16]+i]);
    }
};
struct Construction{
    Bytes path;
    V<u> groups;
    u raw=0,repeated=0,extra=0,fan=0,alive=0,longest=0;
    void project(const Route&s,u a,Linked&o){
        raw=repeated=extra=fan=alive=longest=0;
        groups.assign(s.end.size()-1,0);
        o.edge.resize(a);
        o.ends.clear();o.ends.push_back(0);
        o.pool.clear();o.pool.reserve(s.spell.size()+s.direct.size()-a);
        u last=~0u,length=~0u,here=0;
        for(u x=0;x<a;x++){
            path.clear();
            u slot=x,v;
            for(;;){
                if(slot==s.origin){o.start=x;o.skip=path.size()+s.skip;here++;}
                v=s.direct[slot];
                if(v>=Route::terminal)break;
                path.push_back(b(v>>20));raw++;
                slot=v&Route::literal_mask;
                assert(slot>=a);
            }
            auto tag=s.tag(v);u lo=s.end[tag],hi=s.end[tag+1];
            if(tag==last&&path.size()==length&&std::equal(path.begin(),path.end(),o.pool.begin()+o.ends[o.ends.size()-2])){
                repeated+=length;
            }else{
                u num=++groups[tag];
                if(num>1){extra+=hi-lo;if(num==2)alive++;}
                fan=std::max(fan,num);
                o.pool.insert(o.pool.end(),path.begin(),path.end());
                o.pool.insert(o.pool.end(),s.spell.begin()+lo,s.spell.begin()+hi);
                o.ends.push_back(o.pool.size());
                last=tag;length=path.size();
            }
            longest=std::max(longest,length+hi-lo);
            o.edge[x]=((o.ends.size()-2)<<16)|(v&Route::anchor_mask);
        }
        assert(here==1&&a+raw==s.direct.size());
        assert(std::all_of(groups.begin(),groups.end(),[](u v){return v>0;}));
        assert(s.spell.size()+raw+extra==o.pool.size()+repeated);
    }
};
}
