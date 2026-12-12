#pragma once
#include "inspect.hpp"
#include <queue>
#include <span>
#include <limits>
namespace reset {
using namespace branch;
using ll=int64_t;
using Bytes=V<byte_t>;
using Read=span<const byte_t>;

inline bool expand(Read w, Bytes& out){
    for(u p=0;p<w.size();){
        byte_t a=w[p++];
        if(p+2<w.size()&&w[p]==a&&w[p+1]==a&&w[p+2]==a){
            p+=3;if(p==w.size())return false;
            out.insert(out.end(),4+w[p++],a);
        }else out.push_back(a);
    }
    return true;
}
inline u hash3(Read w){
    assert(w.size()>=3);
    u t=(u(w[0])<<16)|(u(w[1])<<8)|u(w[2]);
    t^=t>>16;t*=0x7feb352dU;t^=t>>15;t*=0x846ca68bU;
    return t^(t>>16);
}
// A Dinic solver for minimum-weight closure. The reachable side represents 1.
struct Flow{
    struct Edge{u to,next;ll cap;};
    static constexpr ll inf=1LL<<50;
    static constexpr u source=0,sink=1;
    V<u> head,cur,dist,q;
    V<Edge> edges;
    ll negative=0;
    explicit Flow(u count):head(count,none),cur(count),dist(count),q(count){}
    void arc(u a,u b,ll cap){
        if(a==b||!cap)return;
        edges.push_back({b,head[a],cap});head[a]=edges.size()-1;
        edges.push_back({a,head[b],0});head[b]=edges.size()-1;
    }
    void cost(u i,ll delta){
        if(delta<0){arc(source,i,-delta);negative+=delta;}
        else arc(i,sink,delta);
    }
    bool bfs(){
        fill(dist.begin(),dist.end(),none);
        q[0]=source;dist[source]=0;
        u end=1;
        for(u j=0;j<end;++j){
            u v=q[j];
            for(u i=head[v];i!=none;i=edges[i].next){
                auto&e=edges[i];
                if(e.cap>0&&dist[e.to]==none){
                    q[end++]=e.to;
                    dist[e.to]=dist[v]+1;
                }
            }
        }
        return dist[sink]!=none;
    }
    ll send(u v,ll cap){
        if(v==sink)return cap;
        ll f=0;
        for(u&i=cur[v];i!=none;i=edges[i].next){
            auto&e=edges[i];
            if(!e.cap||dist[e.to]!=dist[v]+1)continue;
            ll h=send(e.to,min(cap-f,e.cap));
            f+=h;e.cap-=h;edges[i^1].cap+=h;
            if(f==cap)break;
        }
        return f;
    }
    ll solve(){
        ll f=0;
        while(bfs()){
            cur=head;
            ll gain=send(source,inf);
            assert(gain>0);f+=gain;
            assert(f<inf);
        }
        return f+negative;
    }
    bool true_at(u i)const{return dist[i]!=none;}
};
struct Route {
    // LF steps for a final ordering control. Label is a packet index.
    V<Cell> table;
    V<u> dest;
    explicit Route(const Builder&b,bool wire=true){
        const auto&g=b.g;
        if(wire)table.resize(g.mass);
        dest.resize(g.arc.size(),none);
        array<Cell,256> label{};
        for(u i=0;i<g.node.size();i++){
            auto&v=g.node[i];
            for(u j=v.in;j<v.past;j++)dest[g.incoming[j]]=i;
            if(!wire)continue;
            for(u j=v.begin;j<v.end;j++){
                auto&e=g.arc[j];label[e.a]={e.slot,j};
            }
            u h=v.base;
            for(u j=v.left;j<=v.right;j++){
                auto [p,q,a]=b.l[j];auto&c=label[a];
                u w=min(q,v.hi)-max(p,v.lo);
                for(u k=0;k<w;++k){
                    table[h++]=c;c.next++;
                }
            }
            assert(h==v.base+v.hi-v.lo);
        }
    }
};
enum Rule:u{first=0,last=1,minimum_hash=2,min_raw=3,min_decoded=4};
struct Cuts{
    V<u> d,p,ids;
    u best=none;
    int factor=0;
    u gap(u index,bool decoded)const{
        return decoded?p[index]:d[index]-d[0];
    }
};
struct Options {
    const Builder&b;
    const Route&r;
    V<Cuts> list;
    V<Bytes> material;
    u missing=0,unhit=0,mass=0,ids=2;
    explicit Options(const Builder&b_,const Route&r_):b(b_),r(r_){
        for(const auto& v:b.g.node){
            Cuts t;
            Read w(v.key.data(),b.k);
            t.factor=int(v.end-v.begin)-int(v.past-v.in);
            Bytes out;u low=none;
            for(u j=2;j<b.k;++j){
                if(w[j-1]==w[j])continue;
                u k=j-1;
                while(k>0&&w[k-1]==w[j-1])--k;
                if(!k||j-k>3)continue;
                if(!t.d.empty()){
                    assert(expand(w.subspan(t.d.back(),j-t.d.back()),out));
                }
                if(j-k==1){
                    u score=hash3(w.subspan(j-2,3));
                    if(score<low||t.best==none){low=score;t.best=t.d.size();}
                }
                t.ids.push_back(t.ids.empty()?Flow::source:ids++);
                t.d.push_back(j);t.p.push_back(out.size());
            }
            if(t.d.empty()){++missing;mass+=v.hi-v.lo;}
            if(t.best==none)++unhit;
            list.push_back(move(t));
        }
        for(auto&e:b.g.arc){
            Bytes s;b.emit_lf(e.word,s);
            reverse(s.begin(),s.end());
            auto&key=b.g.node[e.source].key;
            s.insert(s.end(),key.begin(),key.begin()+b.k);
            auto&to=b.g.node[r.dest[material.size()]].key;
            assert(equal(s.begin(),s.begin()+b.k,to.begin()));
            material.push_back(move(s));
        }
    }
    bool supported(Rule rule)const{return rule==minimum_hash?!unhit:!missing;}
    V<u> pick(Rule rule)const{
        assert(supported(rule));
        V<u> w(list.size());
        if(rule<=minimum_hash){
            for(u i=0;i<list.size();++i){
                auto&t=list[i];
                w[i]=rule==first?0:rule==last?u(t.d.size()-1):t.best;
            }
            return w;
        }
        const bool decoded=rule==min_decoded;
        Flow f(ids);
        for(auto&t:list)for(u j=1;j<t.d.size();++j){
            f.cost(t.ids[j],ll(t.factor)*(t.gap(j,decoded)-t.gap(j-1,decoded)));
            if(j>1)f.arc(t.ids[j],t.ids[j-1],Flow::inf);
        }
        // Monotone scan. Imply only the strongest threshold for a given j.
        for(u i=0;i<b.g.arc.size();++i){
            auto&e=b.g.arc[i];
            u len=b.pool[e.word].len;
            auto&x=list[e.source];auto&y=list[r.dest[i]];
            if(len+x.d.front()>=y.d.back()||e.source==r.dest[i])continue;
            u h=0;
            for(u j=0;j<y.d.size();++j){
                u old=h;
                while(h<x.d.size()&&len+x.d[h]<y.d[j])++h;
                if(h!=old)f.arc(y.ids[j],h==x.d.size()?Flow::sink:x.ids[h],Flow::inf);
            }
        }
        ll optimum=f.solve(),cost=0;
        for(u i=0;i<list.size();++i){
            auto&t=list[i];
            for(u j=1;j<t.ids.size();++j)if(f.true_at(t.ids[j])){
                assert(w[i]==j-1);w[i]=j;
            }
            cost+=ll(t.factor)*t.gap(w[i],decoded);
        }
        assert(cost==optimum);
        return w;
    }
    bool feasible(const V<u>&w)const{
        for(u i=0;i<r.dest.size();++i){
            auto&e=b.g.arc[i];
            auto x=e.source,y=r.dest[i];
            if(b.pool[e.word].len+list[x].d[w[x]]<list[y].d[w[y]])return false;
        }
        return true;
    }
    Read spelling(u i,const V<u>&w)const{
        auto&e=b.g.arc[i];auto x=e.source,y=r.dest[i];
        u lo=list[y].d[w[y]],hi=b.pool[e.word].len+list[x].d[w[x]];
        assert(lo<=hi);
        return Read(material[i]).subspan(lo,hi-lo);
    }
};
}
