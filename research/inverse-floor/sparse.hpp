#pragma once
#include "project.hpp"
namespace chains {
struct Interval{
    u row,width;
    byte_t a,b;
};
struct Start{
    u pos;
    byte_t a,b;
    auto operator<=>(const Start&) const=default;
};
struct Edits{
    V<Start> ok;
    u end;
    bool valid;
    Edits(u n,const V<Start>&starts):end(n),valid(true){
        u after=0;
        for(auto s:starts){
            assert(s.pos<n);
            if(s.pos<after)continue;
            if(n-s.pos<4)break;
            if(n-s.pos==4){valid=false;break;}
            ok.push_back(s);
            after=s.pos+5;
            end=end-1+s.b;
        }
    }
};
struct Scars{
    V<Interval> cuts;
    V<u> rows;
    V<Start> value;
    u probes=0,visits=0,retired=0;
    static u tri(const State&v){return (u(v.key[0])<<16)+(u(v.key[1])<<8)+v.key[2];}
    // Call on the just-completed 3 -> 4 split.
    explicit Scars(const Builder&b,u before){
        assert(b.k==4&&before<=b.circuits.size());
        for(u i=0;i<before;++i){
            auto&r=b.circuits[i];
            if(r.period==1){
                assert(r.words.size()==1);
                byte_t a=b.pool[r.words.front()].head[0];
                cuts.push_back({r.root,r.width,a,a});++retired;
            }
        }
        auto&t=b.tmp;auto&g=b.aux;
        for(u a=0;a<256;++a){
            u key=a*0x010101;
            auto it=lower_bound(g.node.begin(),g.node.end(),key,
                [&](const State&v,u j){++probes;return tri(v)<j;});
            if(it==g.node.end()||tri(*it)!=key)continue;
            for(u i=it->begin;i<it->end;++i){
                auto&e=g.arc[i];++visits;
                if(e.a!=a)continue;
                assert(e.dst>=it->lo&&e.dst+e.width<=it->hi&&b.pool[e.word].len==1);
                u q=e.dst;
                for(u h=t.front[i];h!=none;h=t.part[h].link){
                    auto&p=t.part[h];auto&v=t.kids[p.source];
                    assert(p.width&&p.prior==i);
                    cuts.push_back({q,p.width,byte_t(a),v.letter});
                    q+=p.width;
                }
                assert(q==e.dst+e.width);
                break;
            }
        }
        sort(cuts.begin(),cuts.end(),[](auto x,auto y){return x.row<y.row;});
        for(auto g:cuts)for(u i=0;i<g.width;++i){
            u q=g.row+i;assert(rows.empty()||rows.back()<q);
            rows.push_back(q);value.push_back({q,g.a,g.b});
        }
    }
};
struct Located{
    V<Start> byrow,sorted;
    Located(const Book&b,const Scars&s,const Marks&m){
        byrow=s.value;
        if(b.shut){
            assert(b.shut==b.n&&m.pin.empty()&&m.frozen==s.rows);
            for(u i=0;i<byrow.size();++i){
                auto z=m.ring[i];
                byrow[i].pos=(z.shift+b.n-b.mark.shift%b.n)%b.n;
            }
        }else{
            assert(m.row==s.rows&&m.frozen.empty());
            auto&g=b.graph;
            Link link(g);
            V<u> at(g.mass);
            u root=g.v[b.mark.at].base+b.mark.pos,x=root;
            u d=b.n-b.mark.shift;
            for(u i=0;i<g.mass;++i){
                auto e=link.slots[x];
                auto n=g.a[e.label].len;
                d=d>=n?d-n:b.n+d-n;
                x=e.next;
                at[x]=d;
                assert(x!=root||i+1==g.mass);
            }
            assert(x==root&&d==(b.n-b.mark.shift)%b.n);
            for(u i=0;i<byrow.size();++i){
                auto z=m.pin[i];
                byrow[i].pos=(at[g.v[z.at].base+z.pos]+z.shift)%b.n;
            }
        }
        sorted=byrow;
        sort(sorted.begin(),sorted.end());
        for(u i=1;i<sorted.size();i++)assert(sorted[i-1].pos<sorted[i].pos);
    }
};
}
