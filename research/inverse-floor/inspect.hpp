#pragma once
#include "branch.hpp"
#include <iostream>
namespace branch {
// Audits, disconnected oracle and explicit graph-only completion.
// A successor table appears ONLY here, never in Builder.
struct Truth{
    V<byte_t> L,F;
    V<u> h,P;
    array<u,K+2> count{};
    explicit Truth(const V<u>& packed,bool deep){
        for(u w:packed)L.insert(L.end(),w>>8,byte_t(w));
        u n=L.size();
        h.resize(n);F.resize(n);P.resize(n);
        array<u,256> c{};
        for(auto a:L)++c[a];
        u x=0;for(auto&q:c){u w=q;q=x;x+=w;}
        for(u i=0;i<n;i++){
            h[i]=c[L[i]]++;
            F[h[i]]=L[i];P[h[i]]=i;
        }
        if(deep){
            count[0]=1;
            for(u i=1;i<n;i++){
                u a=i-1,b=i,k=0;
                while(k<=K&&F[a]==F[b]){a=P[a];b=P[b];++k;}
                if(k<=K)++count[k+1];
            }
            for(u j=1;j<count.size();j++)count[j]+=count[j-1];
        }
    }
    V<byte_t> answer(u p)const{
        V<byte_t> out(L.size());
        for(auto i=out.rbegin();i!=out.rend();++i){*i=L[p];p=h[p];}
        return out;
    }
    void check(const Builder&b,bool keys)const{
        const Graph&g=b.g;
        auto& stats=b.stats.back();
        if(count[0])assert(stats.d==count[b.k]&&stats.next==count[b.k+1]);
        V<u> id(g.mass);
        for(auto&v:g.node){
            assert(v.hi>v.lo&&v.end>v.begin+1);
            assert(b.l[v.left].first<=v.lo&&b.l[v.left].last>v.lo);
            assert(b.l[v.right].first<v.hi&&b.l[v.right].last>=v.hi);
            for(u i=v.lo;i<v.hi;i++){
                id[v.base+i-v.lo]=i;
                if(keys){
                    u t=i;
                    for(u j=0;j<b.k;++j){assert(v.key[j]==F[t]);t=P[t];}
                }
            }
        }
        array<u,256> packet{},pos{};
        V<u> dst(g.arc.size());
        V<V<byte_t>> dictionary(g.arc.size());
        for(u i=0;i<g.arc.size();i++){
            auto &e=g.arc[i];auto &w=b.pool[e.word];
            auto &word=dictionary[i];b.emit_lf(e.word,word);
            assert(word.size()==w.len&&word[0]==e.a);
            for(u j=0;j<min(w.len,K);++j)assert(w.head[j]==word[w.len-1-j]);
        }
        for(u j=0;j<g.node.size();j++){
            auto&v=g.node[j];
            for(u i=v.begin;i<v.end;++i){
                auto&e=g.arc[i];
                assert(e.source==j);
                packet[e.a]=i;
                pos[e.a]=0;
            }
            for(u i=v.lo;i<v.hi;i++){
                u a=L[i],code=packet[a];
                auto &e=g.arc[code];assert(code>=v.begin&&code<v.end);
                u y=i;
                for(auto letter:dictionary[code]){
                    assert(L[y]==letter);
                    y=h[y];
                }
                assert(y==e.dst+pos[a]&&y==id[e.slot+pos[a]]);
                ++pos[a];
            }
            for(u i=v.begin;i<v.end;++i){auto&e=g.arc[i];assert(pos[e.a]==e.width);}
        }
        uint64_t weight=stats.weighted;
        for(auto&r:b.circuits){
            V<byte_t> cycle;
            for(u word:r.words)b.emit_lf(word,cycle);
            assert(cycle.size()==r.period);
            for(u i=0;i<r.width;i++){
                u p=r.root+i;
                for(auto letter:cycle){assert(L[p]==letter);p=h[p];}
                assert(p==r.root+i);
            }
            weight+=uint64_t(r.width)*r.period;
        }
        assert(weight==b.n);
        if(b.k&&keys){
            V<bool> found(b.n);
            for(auto&bridge:b.moves.back()){
                for(u p=bridge.lo;p<bridge.hi;++p){
                    assert(!found[p]);found[p]=true;
                    u y=p;
                    for(u d=0;d<bridge.delay;d++)y=h[y];
                    assert(y==bridge.to+(p-bridge.lo));
                }
            }
        }
    }
};
struct Cell{u next,label;};
struct Ready{
    V<Cell> table;
    explicit Ready(const Builder& b){
        auto&g=b.g;
        table.resize(g.mass);
        array<Cell,256> next{};
        for(auto&v:g.node){
            for(u j=v.begin;j<v.end;++j){
                auto&e=g.arc[j];next[e.a]={e.slot,e.word};
            }
            u d=v.base;
            for(u i=v.left;i<=v.right;i++){
                auto [l,h,a]=b.l[i];
                auto &item=next[a];
                u cnt=min(h,v.hi)-max(l,v.lo);
                for(u k=0;k<cnt;++k){
                    table[d++]=item;
                    ++item.next;
                }
            }
            assert(d==v.base+v.hi-v.lo);
        }
    }
    V<byte_t> decode(const Builder&b,u mark)const{
        Position p{mark,0};
        for(u i=0;i<b.k;i++)p=b.move_mark(i,p);
        V<byte_t> cycle;
        for(auto&v:b.g.node)if(v.lo<=p.row&&p.row<v.hi){
            u start=p.row-v.lo+v.base,x=start;
            do{
                Cell step=table[x];
                b.emit_lf(step.label,cycle);
                x=step.next;
                assert(cycle.size()<=b.n);
            }while(x!=start);
            break;
        }
        if(cycle.empty())for(auto&z:b.circuits)if(z.root<=p.row&&p.row<z.root+z.width){
            for(u w:z.words)b.emit_lf(w,cycle);
            break;
        }
        assert(cycle.size()&&cycle.size()<=b.n);
        V<byte_t> answer(b.n);
        u idx=(cycle.size()-p.shift%cycle.size())%cycle.size();
        for(auto it=answer.rbegin();it!=answer.rend();++it){
            *it=cycle[idx];if(++idx==cycle.size())idx=0;
        }
        return answer;
    }
};
}
