#pragma once
#include "prediction.hpp"
#include "reset.hpp"
namespace eventcost {
using namespace predict;
using reset::expand;
using reset::Read;
using reset::Flow;
using reset::Options;
using reset::ll;
struct Domain{
    V<u> d,p,ids;
    int factor=0;
    u best=none;
    u value(u x)const{return d[x];}
    void threshold(Flow&f)const{
        for(u i=1;i<d.size();++i){
            if(i>1)f.arc(ids[i],ids[i-1],Flow::inf);
            f.cost(ids[i],ll(factor)*(p[i]-p[i-1]));
        }
    }
    void make(V<u> &&cuts,Read parent){
        d=move(cuts);
        Bytes debt;
        for(u i=0;i<d.size();++i){
            if(i)assert(expand(parent.subspan(d[i-1],d[i]-d[i-1]),debt));
            p.push_back(debt.size());
        }
    }
};
struct Pair{
    u type,gap;
    bool operator<(const Pair&o)const{return type<o.type||(type==o.type&&gap<o.gap);}
    bool operator==(const Pair&o)const{return type==o.type&&gap==o.gap;}
};
struct Cover{
    u start,old,aux=none,constant=0;
    Bytes material;
    V<Pair> pairs;
};
struct Model{
    const Prediction&z;
    const Spelling&s;
    V<Domain> dom;
    V<Cover> group;
    V<u> family;
    u ids=2,vars=0,allpairs=0,active_pairs=0;
    bool support=true,hash=true;
    explicit Model(const Prediction&z_,const Spelling&s_,const Options&t,bool tied):z(z_),s(s_),family(z.g.arc.size(),none){
        if(t.missing){support=false;return;}
        V<u> index(z.g.node.size(),none);
        for(u e=0;e<z.g.arc.size();e++)if(z.first[e]!=none){
            auto&arc=z.g.arc[e];
            u v=arc.source;
            if(index[v]==none||!tied){
                auto&c=t.list[v];
                if(c.best==none)hash=false;
                index[v]=dom.size();
                dom.push_back({c.d,c.p,{},0,c.best});
            }
            family[e]=group.size();
            group.emplace_back();
            auto&h=group.back();
            h.start=index[v];h.old=s.required[e];
            ++dom[h.start].factor;
            auto p=s.lf.begin()+s.base[e];
            h.material.assign(p,p+h.old);
            reverse(h.material.begin(),h.material.end());
            auto key=z.g.node[v].key.begin();
            h.material.insert(h.material.end(),key,key+z.b.k);
        }
        vars=dom.size();
        for(u j=0;j<z.events;++j){
            auto&h=group[family[s.which[j]]];
            auto&t=group[family[s.which[s.next[j]]]];
            h.pairs.push_back({t.start,h.old-s.len[j]});
        }
        V<u> marks;
        Bytes gross;
        for(auto&h:group){
            auto&v=h.pairs;
            sort(v.begin(),v.end());v.erase(unique(v.begin(),v.end()),v.end());
            u hi=none,lo=none;
            for(auto q:v){
                hi=min(hi,q.gap+dom[q.type].d.back());
                lo=min(lo,q.gap+dom[q.type].d.front());
            }
            allpairs+=v.size();
            assert(hi<z.b.k&&lo<=hi);
            gross.clear();
            u end=h.old+dom[h.start].d[0];
            assert(end>=lo&&expand(Read(h.material).subspan(lo,end-lo),gross));
            h.constant=gross.size();
            // If only one exit can set the longest word there is
            // no need to model the minimum itself.
            u only=none,n=0;
            marks.clear();
            for(auto q:v)if(q.gap+dom[q.type].d.front()<=hi){
                only=q.type;++n;
                for(u d:dom[q.type].d){
                    if(q.gap+d>hi)break;
                    marks.push_back(q.gap+d);
                }
            }
            active_pairs+=n;
            if(n==1){
                --dom[only].factor;
                h.aux=only;
            }else{
                sort(marks.begin(),marks.end());marks.erase(unique(marks.begin(),marks.end()),marks.end());
                assert(!marks.empty()&&marks.front()==lo&&marks.back()==hi);
                h.aux=dom.size();
                dom.emplace_back();
                dom.back().make(move(marks),h.material);
                dom.back().factor=-1;
            }
        }
        for(auto&x:dom)for(u i=0;i<x.d.size();++i)x.ids.push_back(i?ids++:Flow::source);
    }
    static void limit(Flow&f,const Domain&low,const Domain&high,u c){
        // high <= low + c. Only add an implication when the
        // least legal witness in low actually changes.
        if(low.d[0]+c>=high.d.back()||&low==&high)return;
        u p=0;
        for(u j=0;j<high.d.size();j++){
            u r=p;
            while(p<low.d.size()&&low.d[p]+c<high.d[j])++p;
            if(p>r)f.arc(high.ids[j],p==low.d.size()?Flow::sink:low.ids[p],Flow::inf);
        }
    }
    V<u> solve(ll&val,u&edges)const{
        Flow f(ids);
        for(auto&x:dom)x.threshold(f);
        ll fixed=0;
        for(auto&h:group){
            fixed+=h.constant;
            for(auto q:h.pairs){
                limit(f,dom[h.start],dom[q.type],h.old-q.gap);
                if(h.aux>=vars)limit(f,dom[q.type],dom[h.aux],q.gap);
            }
        }
        edges=f.edges.size()/2;
        val=f.solve()+fixed;
        V<u> w(vars);
        ll check=fixed;
        for(u j=0;j<dom.size();j++){
            auto&x=dom[j];u cut=0;
            for(u i=1;i<x.d.size();++i)if(f.true_at(x.ids[i])){assert(cut+1==i);++cut;}
            check+=ll(x.factor)*x.p[cut];if(j<vars)w[j]=x.d[cut];
        }
        assert(check==val);
        return w;
    }
    ll price(const V<u>&w)const{
        ll res=0;Bytes out;
        for(auto&h:group){
            u a=none,stop=h.old+w[h.start];
            for(auto q:h.pairs){
                u begin=q.gap+w[q.type];
                if(begin>stop)return Flow::inf;
                a=min(a,begin);
            }
            out.clear();assert(expand(Read(h.material).subspan(a,stop-a),out));res+=out.size();
        }
        return res;
    }
    ll brute(uint64_t&count)const{
        V<u> idx(vars),w(vars);
        ll best=Flow::inf;
        while(true){
            for(u i=0;i<vars;++i)w[i]=dom[i].d[idx[i]];
            best=min(best,price(w));++count;
            u i=0;
            while(i<vars&&++idx[i]==dom[i].d.size()){idx[i]=0;i++;}
            if(i==vars)break;
        }
        return best;
    }
    V<u> local(bool minimum)const{
        V<u> w(vars);
        for(u i=0;i<vars;++i)w[i]=dom[i].d[minimum?dom[i].best:0];
        return w;
    }
    u start(u id,const V<u>&w)const{return w[group[family[s.which[id]]].start];}
};
struct Size{
    u raw=0,expanded=0,mass=0,weighted=0,uses=0,live=0,chunk=0,chunk_raw=0;
    u shift=0,link=0,largest=0,variants=0,seam=0;
};
struct Result{
    const Model&m;
    const V<u>&w;
    V<Read> raw;
    V<Bytes> expanded;
    V<u> length,dsize;
    Size z;
    explicit Result(const Model&m_,const V<u>&w_):m(m_),w(w_){
        auto&s=m.s;Bytes scan;
        for(auto&h:m.group){
            u from=none,end=h.old+w[h.start],maxima=none;
            for(auto q:h.pairs){
                from=min(from,q.gap+w[q.type]);
                if(!q.gap)maxima=min(maxima,w[q.type]);
            }
            assert(from<=end);
            if(from<maxima)z.shift++;
            raw.push_back(Read(h.material).subspan(from,end-from));
            expanded.emplace_back();
            assert(expand(raw.back(),expanded.back()));
            z.raw+=end-from;z.expanded+=expanded.back().size();
            z.largest=max(z.largest,u(expanded.back().size()));
            z.live+=from!=end;
        }
        for(u j=0;j<m.z.events;j++){
            u i=m.family[s.which[j]];
            u a=s.len[j]+m.start(j,w);u h=m.start(s.next[j],w);
            assert(a>=h);u n=a-h;
            length.push_back(n);
            assert(n<=raw[i].size());Read label=raw[i].last(n);
            scan.clear();assert(expand(label,scan));
            auto&stored=expanded[i];
            assert(stored.size()>=scan.size());
            assert(equal(scan.rbegin(),scan.rend(),stored.rbegin()));
            dsize.push_back(scan.size());
            z.uses+=n>0;z.chunk+=(scan.size()+31)/32;z.chunk_raw+=(n+31)/32;
            z.mass+=n;z.weighted+=scan.size();
        }
        assert(z.mass==s.weight);
    }
    u audit(Position p,u at,u leaf,const Bytes&ans)const{
        auto&s=m.s;
        if(at==none){assert(s.answer(p,at,leaf)==ans);return 0;}
        u root=s.next[leaf],j=root;
        u dest=m.z.g.arc[s.which[root]].source;
        p.shift+=m.z.depth[at]-m.z.depth[dest];
        V<u> ids,offset;
        do{
            if(length[j])ids.push_back(j);
            j=s.next[j];assert(ids.size()<=m.z.events);
        }while(j!=root);
        assert(!ids.empty());
        reverse(ids.begin(),ids.end());
        u period=0;
        for(u id:ids){offset.push_back(period);period+=length[id];}
        int64_t diff=int64_t(p.shift)-m.start(root,w)-m.z.b.n;
        u x=(diff%period+period)%period;
        j=upper_bound(offset.begin(),offset.end(),x)-offset.begin()-1;
        u skip=x-offset[j],emitted=0,fragments=0;
        Bytes decoded,expected;
        bool actual=true;
        while(emitted<ans.size()){
            u id=ids[j],i=m.family[s.which[id]];
            u width=length[id];
            u n=min(u(ans.size())-emitted,width-skip);
            Read label=raw[i].last(width).subspan(skip,n);
            assert(n&&!memcmp(label.data(),ans.data()+emitted,n));
            if(n==width){
                auto&e=expanded[i];decoded.insert(decoded.end(),e.end()-dsize[id],e.end());
            }else{
                fragments+=n;
                if(!expand(label,decoded)){assert(n+emitted==ans.size());actual=false;}
            }
            emitted+=n;skip=0;if(++j==ids.size())j=0;
        }
        bool ok=expand(ans,expected);
        assert(ok==actual&&decoded==expected);return fragments;
    }
};
}
