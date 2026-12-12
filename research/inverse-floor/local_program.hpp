#pragma once
#include "project.hpp"
#include <tuple>
namespace chains {
struct Index{u next,span;};
struct Program{
    const Book&b;
    Rule r;
    V<V<u>> hot;
    Bytes pool,literal;
    // Unit = one unique source chunk. Use array indexes the units.
    // Starts and proposed count positions are coordinates in use.
    V<u> unit,use,starts,alarms;
    V<Index> rows;
    u root=0,split=0,shared=0,hot_bytes=0,literal_bytes=0;
    u put(size_t begin,u n){
        assert(n);
        u id=unit.size();
        for(u j=0;j<n;j+=32){
            assert(begin+j<(1u<<26));
            unit.push_back((u(begin+j)<<6)|min(n-j,32u));
        }
        return id;
    }
    void backwards(u at,u n){
        for(u j=chunks(n);j;j--)use.push_back(at+j-1);
    }
    void finish(){
        u n=literal.size();
        if(n){
            literal_bytes+=n;
            auto start=pool.size();
            pool.insert(pool.end(),literal.rbegin(),literal.rend());
            backwards(put(start,n),n);literal.clear();
        }
    }
    void append(u level,u id){
        auto e=b.layers[level].cell[id];
        if(r.hot(e)){
            finish();auto&ref=hot[level][id];
            if(ref==none){
                auto i=pool.size();b.emit(level,id,pool);ref=put(i,e.len);
                ++shared;hot_bytes+=e.len;
            }
            backwards(ref,e.len);
        }else if(level&&e.len>=r.len){
            b.layers[level-1].pieces(e,[&](u j){append(level-1,j);});
        }else b.emit_lf(level,id,literal);
    }
    explicit Program(const Book&x,Rule policy,const V<Pin>&pins):b(x),r(policy){
        if(b.shut){
            assert(pins.empty());
            pool.assign(b.lf.rbegin(),b.lf.rend());split=u(b.mark.shift%b.n);
            return;
        }
        assert(b.graph.mass<=65535&&b.graph.a.size()<=65535);
        for(auto&v:b.layers)hot.emplace_back(v.cell.size(),none);
        for(u i=0;i<b.graph.a.size();++i){
            starts.push_back(use.size());
            append(b.rounds,i);finish();
            reverse(use.begin()+starts.back(),use.end());
        }
        starts.push_back(use.size());
        pool.resize(pool.size()+32);
        auto&g=b.graph;
        Link table(g);Prev inv(g,table);
        root=g.v[b.mark.at].base+b.mark.pos;
        V<tuple<u,u,u>> sorted;
        auto need=[&](Pin p,u advance,bool primary){
            auto q=inv.advance(p,advance);
            u label=table.slots[q.from].label;
            sorted.emplace_back(label,q.offset,primary?none:q.from);
        };
        for(auto p:pins)need(p,4,false);
        need(b.mark,0,true);
        sort(sorted.begin(),sorted.end());
        V<pair<u,u>> points;
        u last=none,pos=0,cursor=0;
        for(auto [id,offset,slot]:sorted){
            if(id!=last){pos=starts[id];cursor=0;last=id;}
            while(cursor+(unit[use[pos]]&63)<=offset){
                cursor+=unit[use[pos++]]&63;
                assert(pos<starts[id+1]);
            }
            u lane=offset-cursor;
            assert(lane<32&&pos<(1u<<27));
            u site=(pos<<5)|lane;
            if(slot==none)split=site;
            else points.emplace_back(slot,site);
        }
        sort(points.begin(),points.end());
        u it=0;
        assert(points.size()<=65535);
        for(u i=0;i<g.mass;i++){
            auto e=table.slots[i];u begin=it;
            while(it<points.size()&&points[it].first==i){alarms.push_back(points[it++].second);}
            rows.push_back({e.next|(e.label<<16),begin|(it<<16)});
        }
        assert(it==points.size()&&alarms.size()==pins.size());
    }
    void check()const{
        if(b.shut)return;
        Census c(b);auto t=c.evaluate(r);
        assert(hot_bytes==t.hot&&literal_bytes==t.literal&&use.size()==t.stored);
        Bytes truth;
        for(u id=0;id<b.graph.a.size();id++){
            truth.clear();b.emit(b.rounds,id,truth);
            u p=0;
            for(u i=starts[id];i<starts[id+1];i++){
                u op=unit[use[i]];u n=op&63;
                assert(n&&n<=32&&p+n<=truth.size());
                assert(!memcmp(pool.data()+(op>>6),truth.data()+p,n));
                p+=n;
            }
            assert(p==truth.size());
        }
    }
};
}
