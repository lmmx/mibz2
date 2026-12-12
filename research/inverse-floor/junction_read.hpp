#pragma once
#include "junction.hpp"
#include "inspect.hpp"
namespace junction {
using Bytes=V<byte_t>;
struct Landing{u slot,delay,cycle;};
struct Delivery{
    const Compact&b;
    V<u> start,base,arc_order;
    Bytes letters;
    V<Cell> table;
    u fragments=0;
    explicit Delivery(const Compact&x):b(x){
        auto&g=b.g;
        u p=0;
        for(auto&v:g.v){
            base.push_back(p);p+=v.count();
        }
        assert(p==g.mass);
        auto collect=[&](const Path&e){
            start.push_back(letters.size());
            u a=e.head;
            for(u j=0;j<e.length;++j){
                letters.push_back(b.rows[a].first());
                if(j+1==e.length)assert(a==e.tail);
                a=b.rows[a].link;
            }
            assert(a==none);
        };
        for(auto&e:g.e)collect(e);
        for(auto&e:b.closed)collect(e);
        start.push_back(letters.size());
        assert(letters.size()==b.rows.size());
        table.resize(g.mass);
        array<Cell,256> label{};
        for(u j=0;j<g.v.size();++j){
            auto&v=g.v[j];
            for(u i=v.out;i<v.end;++i){
                u id=g.out[i];auto&e=g.e[id];
                u slot=base[e.to]+b.rows[e.tail].rank()-g.v[e.to].lo;
                assert(e.from==j);
                label[b.rows[e.head].first()]={slot,id};
            }
            u t=base[j];
            auto fill=[&](u a,u w){
                ++fragments;
                auto&step=label[a];
                for(u h=0;h<w;h++){
                    table[t++]=step;++step.next;
                }
            };
            if(v.outdeg()==1){
                auto&e=g.e[g.out[v.out]];
                fill(b.rows[e.head].first(),e.width);
            }else{
                for(u h=v.left;h<=v.right;h++){
                    auto&z=b.l[h];fill(z.a,min(v.hi,z.last)-max(v.lo,z.first));
                }
            }
            assert(t==base[j]+v.count());
        }
    }
    // Pass over the linked material; can be fused with collect above.
    Landing locate(u mark)const{
        auto test=[&](const Path&e,u ring)->Landing{
            u q=e.head;
            for(u j=1;j<=e.length;j++){
                u delta=mark-b.rows[q].rank();
                if(delta<e.width){
                    u slot=ring!=none?none:base[e.to]+b.rows[e.tail].rank()-b.g.v[e.to].lo+delta;
                    return {slot,e.length-j,ring};
                }
                q=b.rows[q].link;
            }
            return {none,none,none};
        };
        for(auto&e:b.g.e){
            auto y=test(e,none);
            if(y.delay!=none)return y;
        }
        for(u j=0;j<b.closed.size();++j){
            auto y=test(b.closed[j],b.g.e.size()+j);
            if(y.delay!=none)return y;
        }
        assert(false);
    }
    Bytes answer(u mark)const{
        auto pos=locate(mark);
        Bytes period;
        auto emit=[&](u id){
            period.insert(period.end(),letters.begin()+start[id],letters.begin()+start[id+1]);
        };
        if(pos.cycle!=none)emit(pos.cycle);
        else{
            u x=pos.slot;
            do{
                auto step=table[x];emit(step.label);x=step.next;
                assert(period.size()<=b.n);
            }while(x!=pos.slot);
        }
        assert(!period.empty());
        u i=(period.size()-pos.delay%period.size())%period.size();
        Bytes out(b.n);
        for(auto it=out.rbegin();it!=out.rend();++it){
            *it=period[i];if(++i==period.size())i=0;
        }
        return out;
    }
    void audit(const Truth&t)const{
        // Each arrival interval at every path step, all ranks. The
        // label for every k-word vertex and all occurrence boundaries
        // can optionally be checked by the separate spectrum audit.
        V<bool> seen(b.n),used(b.rows.size());
        auto steps=[&](const Path&e){
            u at=e.head,prev=none;
            for(u j=0;j<e.length;j++){
                assert(at!=none&&!used[at]);used[at]=true;
                auto h=b.rows[at];u lo=h.rank();assert(lo+e.width<=b.n);
                for(u x=0;x<e.width;x++){
                    assert(!seen[lo+x]&&t.F[lo+x]==h.first());
                    seen[lo+x]=true;
                    if(prev!=none)assert(t.h[prev+x]==lo+x);
                }
                prev=lo;at=h.link;
            }
            assert(at==none);
            if(e.from==none){
                for(u i=0;i<e.width;i++)assert(t.h[prev+i]==b.rows[e.head].rank()+i);
            }
        };
        for(auto&e:b.g.e)steps(e);
        for(auto&e:b.closed)steps(e);
        assert(find(seen.begin(),seen.end(),false)==seen.end());
        assert(find(used.begin(),used.end(),false)==used.end());
        auto&g=b.g;
        V<u> next(g.e.size());
        for(u i=0;i<g.v.size();i++){
            auto&v=g.v[i];
            assert(v.indeg()&&v.outdeg()&&(v.indeg()>1||v.outdeg()>1));
            u y=v.lo;
            for(u j=v.in;j<v.past;j++){
                auto&e=g.e[g.in[j]];
                assert(e.to==i&&b.rows[e.tail].rank()==y);y+=e.width;
            }
            assert(y==v.hi);
            for(u j=v.lo;j<v.hi;++j){
                auto c=table[base[i]+j-v.lo];
                auto&e=g.e[c.label];assert(e.from==i);
                u m=next[c.label]++;
                assert(t.h[j]==b.rows[e.head].rank()+m);
                assert(c.next==base[e.to]+b.rows[e.tail].rank()-g.v[e.to].lo+m);
            }
        }
        for(u i=0;i<g.e.size();++i)assert(g.e[i].width==next[i]);
    }
};
struct Shelf{
    u trails=0,imbalance=0;
    V<u> origin;
    Bytes data;
    explicit Shelf(const Delivery&d){
        auto&b=d.b;
        auto&g=b.g;
        origin.assign(d.start.size()-1,none);
        auto emit=[&](u id,u length){
            u q=d.start[id+1];
            while(length--)data.push_back(d.letters[--q]);
        };
        auto put=[&](u id){
            assert(origin[id]==none);
            origin[id]=data.size();
            emit(id,d.start[id+1]-d.start[id]);
        };
        // Append the common prefix of any backwards extension of the
        // LF trail. Each incoming choice spells the same required bytes.
        auto tail=[&](u v){
            ++trails;
            u left=b.k;
            while(left){
                u id=g.in[g.v[v].in];
                auto&e=g.e[id];
                u n=min(left,e.length);emit(id,n);left-=n;v=e.from;
            }
        };
        u m=g.v.size();
        V<u> take(m),extra(m),hub,seq;
        V<pair<u,u>> stack;
        for(u i=0;i<m;i++){
            auto&v=g.v[i];take[i]=v.out;
            if(v.outdeg()>v.indeg())hub.insert(hub.end(),v.outdeg()-v.indeg(),i);
            else extra[i]=v.indeg()-v.outdeg();
        }
        imbalance=hub.size();
        auto circle=[&](u i){
            stack.emplace_back(i,none);
            u current=none;
            while(stack.size()){
                auto [v,z]=stack.back();
                if(v==m&&!hub.empty()){
                    stack.emplace_back(hub.back(),none);hub.pop_back();
                }else if(v<m&&take[v]<g.v[v].end){
                    u id=g.out[take[v]++];
                    stack.emplace_back(g.e[id].to,id);
                }else if(v<m&&extra[v]){
                    --extra[v];stack.emplace_back(m,none);
                }else{
                    stack.pop_back();
                    // Hierholzer unwinds in forward spelling order.
                    if(z==none){
                        if(current!=none){tail(current);current=none;}
                    }else{
                        assert(current==none||current==g.e[z].to);
                        current=g.e[z].from;put(z);
                    }
                }
            }
            assert(current==none);
        };
        if(!hub.empty())circle(m);
        for(u i=0;i<m;++i)if(take[i]<g.v[i].end)circle(i);
        for(u i=0;i<b.closed.size();++i){
            u id=g.e.size()+i;put(id);++trails;
            for(u left=b.k;left;){
                u n=min(b.closed[i].length,left);emit(id,n);left-=n;
            }
        }
        assert(data.size()==b.rows.size()+b.k*trails);
    }
    void audit(const Delivery&d,const Truth&t,bool deep)const{
        auto&b=d.b;
        auto check=[&](u id,const Path&e){
            assert(origin[id]!=none);
            u p=e.head;
            for(u j=e.length;j>0;--j){
                u at=origin[id]+j-1;
                assert(at+b.k<data.size());
                auto x=b.rows[p];
                for(u i=0;i<(deep?e.width:1u);i++){
                    u y=x.rank()+i;
                    for(u z=0;z<=b.k;z++){
                        assert(data[at+z]==t.F[y]);y=t.P[y];
                    }
                }
                p=x.link;
            }
            assert(p==none);
        };
        for(u i=0;i<b.g.e.size();++i)check(i,b.g.e[i]);
        for(u i=0;i<b.closed.size();++i)check(b.g.e.size()+i,b.closed[i]);
    }
};
}
