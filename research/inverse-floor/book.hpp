#pragma once
#include "condition.hpp"
#include "chain_read.hpp"
namespace chains {
struct Atom{u start,len,width,next;};
struct Layer{
    V<Atom> cell;
    template<class F>void pieces(Atom a,F&&use)const{
        u index=a.start,left=a.len;
        while(left){
            assert(index<cell.size());
            auto x=cell[index];
            assert(x.len&&x.len<=left);
            use(index);
            index=x.next;left-=x.len;
        }
    }
};
struct Book{
    V<Layer> layers;
    Net graph;
    Pin mark;
    Bytes lf;
    u n,shut=0,rounds=0;
    explicit Book(const Builder&b,u primary,u limit,V<Pin>*probes=nullptr):graph(b),mark(pin(b,primary)),n(b.n){
        layers.emplace_back();
        if(mark.at==none){
            Position p{primary,0};for(u i=0;i<b.k;i++)p=b.move_mark(i,p);
            for(auto&z:b.circuits)if(z.root<=p.row&&p.row<z.root+z.width){
                for(u id:z.words)b.emit_lf(id,lf);
                assert(z.period==lf.size()&&z.period==n&&graph.mass==0);
                shut=lf.size();mark.shift=p.shift;break;
            }
            assert(shut);return;
        }
        assert(b.circuits.empty());
        for(auto&e:graph.a){
            layers[0].cell.push_back({u(lf.size()),e.len,e.width,none});
            b.emit_lf(e.old,lf);
        }
        for(u i=0;i<limit;i++){
            Lift lift(graph,mark);
            V<Pin> empty;
            if(probes)for(auto&p:*probes)lift.locate(graph,p);
            Positions extra(probes?*probes:empty);
            Plan p(lift.h,lift.pin,probes?&extra:nullptr);
            auto follows=lift.fold(p);
            for(u j=0;j<follows.size();j++)layers.back().cell[j].next=follows[j];
            lift.discard(p.h);
            layers.emplace_back();
            for(auto&e:p.h.a){
                assert(e.old<(1u<<20)&&e.len<(1u<<20));
                layers.back().cell.push_back({e.old,e.len,e.width,none});
            }
            ++rounds;
            u old=graph.mass;graph=move(p.h);mark=p.pin;
            if(old==graph.mass)break;
        }
    }
    void emit_lf(u level,u id,Bytes&dst)const{
        auto a=layers[level].cell[id];
        if(!level){
            dst.insert(dst.end(),lf.begin()+a.start,lf.begin()+a.start+a.len);
            return;
        }
        layers[level-1].pieces(a,[&](u j){emit_lf(level-1,j,dst);});
    }
    void emit(u level,u id,Bytes&out)const{
        u start=out.size();emit_lf(level,id,out);
        assert(out.size()==start+layers[level].cell[id].len);
        reverse(out.begin()+start,out.end());
    }
};
struct Rule{
    u q,c,len;
    bool hot(Atom a)const{
        return a.width>=q&&a.len>=len&&uint64_t(a.len)*(a.width-1)>=uint64_t(c)*a.width;
    }
};
inline u chunks(u x){return (x+31)/32;}
struct Count{
    u n=0,ops=0,left=0,right=0,literal=0;
    static Count cold(u n){return {n,chunks(n),n,n,n};}
    static Count hot(u n){return {n,chunks(n),0,0,0};}
    void append(Count x){
        ops=ops+x.ops-chunks(right)-chunks(x.left)+chunks(right+x.left);
        left=left==n?n+x.left:left;
        right=x.right==x.n?right+x.n:x.right;
        n+=x.n;literal+=x.literal;
    }
};
struct Tally{
    u hot=0,labels=0,stored=0,commands=0,literal=0,cold_payload=0,hits=0;
};
struct Census{
    const Book&book;
    Rule rule;
    V<V<Count>> known;
    Tally total;
    explicit Census(const Book&b):book(b),rule(){
        known.resize(b.layers.size());
        for(u i=0;i<known.size();i++)known[i].resize(b.layers[i].cell.size());
    }
    Count account(u lev,u id){
        auto&summary=known[lev][id];
        if(summary.n)return summary;
        auto x=book.layers[lev].cell[id];
        if(rule.hot(x)){
            total.hot+=x.len;total.labels++;
            summary=Count::hot(x.len);
        }else if(lev&&x.len>=rule.len&&rule.q!=none){
            book.layers[lev-1].pieces(x,[&](u j){summary.append(account(lev-1,j));});
        }else summary=Count::cold(x.len);
        assert(summary.n==x.len);return summary;
    }
    Tally evaluate(Rule r){
        rule=r;total={};
        for(auto&k:known)fill(k.begin(),k.end(),Count{});
        auto&v=book.layers.back().cell;
        for(u i=0;i<v.size();++i){
            auto x=account(book.rounds,i);
            total.literal+=x.literal;
            total.cold_payload+=x.literal*v[i].width;
            total.stored+=x.ops;total.commands+=x.ops*v[i].width;
            total.hits+=x.n*v[i].width;
        }
        assert(total.hits+book.shut==book.n);
        return total;
    }
};
inline bool possible(const Bytes&word,u j){
    for(u i=j>4?j-4:0;i+1<j;++i)if(word[i]!=word[i+1])return false;
    return true;
}
struct Cost{
    u candidates=0,used=0,words=0,real=0,width=0,longest=0;
    explicit Cost(const Book&b){
        Bytes run;
        for(u id=0;id<b.graph.a.size();id++){
            run.clear();b.emit(b.rounds,id,run);
            auto&e=b.graph.a[id];words+=e.len;real+=e.len*e.width;width=max(width,e.width);
            longest=max(longest,e.len);
            for(u j=0;j<run.size();++j)if(possible(run,j)){
                candidates++;used+=e.width;
            }
        }
        assert(real+b.shut==b.n);
    }
};
}
