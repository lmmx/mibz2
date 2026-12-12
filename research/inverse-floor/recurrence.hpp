#pragma once
#include "ordinal.hpp"
namespace chains {
// All packet IDs at a common target are in order of arrival, occupying
// its whole interval. Output occurrences of one ID are stable.
struct Packet{u from,to,width,len,slot,old,key;};
struct Piece{u id,width;};
struct Vertex{u base,width,in,past,out,end;};
struct Net{
    V<Packet> a;
    V<Piece> r;
    V<Vertex> v;
    u mass=0;
    size_t bytes()const{return a.size()*sizeof(Packet)+v.size()*sizeof(Vertex)+r.size()*sizeof(Piece);}
    void emit(Vertex&z,u id,u w){
        if(z.end>z.out&&r.back().id==id)r.back().width+=w;
        else {r.push_back({id,w});z.end++;}
    }
    Net()=default;
    explicit Net(const Builder&b){
        auto&g=b.g;
        mass=g.mass;
        V<u> remap(g.arc.size());
        for(u j=0;j<g.node.size();++j){
            auto&x=g.node[j];v.push_back({x.base,x.hi-x.lo,x.in,x.past,0,0});
            for(u i=x.in;i<x.past;i++){
                auto id=g.incoming[i];remap[id]=i;
                auto&e=g.arc[id];
                a.push_back({e.source,j,e.width,b.pool[e.word].len,e.slot,e.word,e.a});
            }
        }
        array<u,256> tag{};
        for(u j=0;j<g.node.size();++j){
            auto&x=g.node[j];auto&z=v[j];
            z.out=z.end=r.size();
            for(u i=x.begin;i<x.end;i++)tag[g.arc[i].a]=remap[i];
            for(u i=x.left;i<=x.right;i++){
                auto&p=b.l[i];emit(z,tag[p.a],min(x.hi,p.last)-max(x.lo,p.first));
            }
        }
    }
};
struct Pin{u at=none,pos=0;uint64_t shift=0;};
struct Record{u first,width,id;};
struct Anchor{u at,start,next,p;};
struct Positions{
    struct Query{u place,index;};
    V<Pin>& input;
    V<Query> in,removal;
    explicit Positions(V<Pin>&p):input(p){
        for(u i=0;i<p.size();++i)in.push_back({p[i].at,i});
        order(in);
    }
    static void order(V<Query>&x){
        sort(x.begin(),x.end(),[](Query a,Query b){return a.place<b.place;});
    }
    void defer(u v,u base,const AVL&tree){
        auto it=lower_bound(in.begin(),in.end(),v,[](Query x,u j){return x.place<j;});
        for(;it!=in.end()&&it->place==v;it++){
            auto&p=input[it->index];
            removal.push_back({tree.lookup(base+p.pos),it->index});
        }
    }
    void apply(const V<Record>&records,const V<u>&map,const V<u>&depth,const Net&h){
        assert(removal.size()==input.size());
        order(removal);
        V<u> inverse(h.v.size()),count(h.a.size());
        for(u i=0;i<map.size();++i)if(map[i]!=none)inverse[map[i]]=i;
        u j=0;
        for(auto r:records){
            auto&e=h.a[r.id];
            while(j<removal.size()&&removal[j].place<r.first+r.width){
                auto t=removal[j++];assert(t.place>=r.first);
                auto&p=input[t.index];
                u after=inverse[e.to];
                assert(depth[p.at]>=depth[after]);
                auto shift=p.shift+depth[p.at]-depth[after];
                u slot=e.slot+count[r.id]+t.place-r.first;
                p={e.to,slot-h.v[e.to].base,shift};
                assert(p.pos<h.v[p.at].width);
            }
            count[r.id]+=r.width;
        }
        assert(j==removal.size());
    }
};
struct Charge{
    u tax=0,cycles=0,bands=0,eruns=0,switches=0,slices=0,tree_peak=0,width_peak=0,searches=0,maxpath=0;
    size_t memory=0;
};
struct Plan{
    const Net&g;
    Net h;
    V<u> def,depth,map,first;
    V<Record> log;
    AVL tree;
    Charge bill;
    Pin pin;
    u track=none,prev=none;
    Positions*many;
    struct Ignore{void operator()(const Packet&,const Packet&,u,u)const{}};
    template<class Notify=Ignore>
    explicit Plan(const Net&n,Pin p,Positions* batch=nullptr,Notify note={}):g(n),def(g.v.size(),none),depth(g.v.size()),map(g.v.size(),none),first(g.a.size(),none),pin(p),many(batch){
        choose();reduce();stitch(note);
        assert(h.r.size()<=bill.eruns+bill.switches);
        assert(h.a.size()<=bill.bands+bill.switches);
        assert(bill.slices<=bill.bands+2*bill.eruns);
        bill.memory+=4*(def.size()+depth.size()+map.size()+first.size())+log.size()*sizeof(Record)+tree.t.size()*sizeof(AVL::Node);
        bill.searches=tree.reads;
    }
    void choose(){
        for(u i=0;i<g.a.size();i++){
            auto&e=g.a[i];u&j=def[e.from];
            if(j==none||g.a[j].width<e.width||(g.a[j].width==e.width&&g.a[j].key>e.key))j=i;
        }
        V<u> seen(g.v.size(),none);
        for(u i=0;i<def.size();i++)if(seen[i]==none){
            u j=i;
            while(seen[j]==none){seen[j]=i;j=g.a[def[j]].to;}
            if(seen[j]!=i)continue;
            u cut=j;
            for(u q=g.a[def[j]].to;q!=j;q=g.a[def[q]].to){
                auto a=g.a[def[q]].width,b=g.a[def[cut]].width;
                if(a<b||(a==b&&q<cut))cut=q;
            }
            ++bill.cycles;bill.tax+=g.a[def[cut]].width;def[cut]=none;
        }
        u offset=0;
        for(u i=0;i<g.a.size();i++)if(def[g.a[i].from]!=i){
            first[i]=offset;offset+=g.a[i].width;++bill.bands;
        }
        for(u j=0;j<g.v.size();j++){
            auto&v=g.v[j];
            u w=v.width-(def[j]==none?0:g.a[def[j]].width);
            if(!w)continue;
            map[j]=h.v.size();
            h.v.push_back({h.mass,w,0,0,0,0});h.mass+=w;
        }
        assert(offset==h.mass&&h.mass<=g.mass);
    }
    void reduce(){
        V<Anchor> frames;
        V<u> last(g.a.size(),none);
        u wanted=pin.at;
        for(u root=0;root<g.v.size();root++)if(def[root]==none){
            frames.push_back({root,0,g.v[root].in,0});
            while(!frames.empty()){
                auto&f=frames.back();
                auto&v=g.v[f.at];
                if(f.next<v.past){
                    u id=f.next++;auto&e=g.a[id];
                    u base=f.p;f.p+=e.width;
                    if(first[id]==none){
                        depth[e.from]=depth[f.at]+e.len;
                        bill.maxpath=max(bill.maxpath,depth[e.from]);
                        frames.push_back({e.from,base,g.v[e.from].in,base});
                    }else tree.append({id,first[id],e.width});
                    continue;
                }
                assert(tree.count()==f.p&&f.p==f.start+v.width);
                bill.width_peak=max(bill.width_peak,f.p);
                if(many)many->defer(f.at,f.start,tree);
                if(f.at==wanted)track=tree.lookup(f.start+pin.pos);
                u j=map[f.at];
                if(j==none){frames.pop_back();continue;}
                auto&z=h.v[j];z.in=h.a.size();
                u digit=f.start,deleted=0;
                bool before=false;
                for(u i=v.out;i<v.end;i++){
                    auto x=g.r[i];
                    bool keep=x.id==def[f.at];
                    if(i!=v.out&&keep!=before)++bill.switches;
                    before=keep;
                    if(keep){digit+=x.width;continue;}
                    ++bill.eruns;
                    while(x.width){
                        auto s=tree.take(digit,x.width);x.width-=s.width;
                        ++bill.slices;
                        if(h.a.size()==z.in||h.a.back().old!=s.id){
                            auto&e=g.a[s.id];
                            assert(last[s.id]!=f.at);last[s.id]=f.at;
                            assert(map[e.from]!=none&&depth[e.to]>=depth[f.at]);
                            h.a.push_back({map[e.from],j,0,e.len+depth[e.to]-depth[f.at],z.base+deleted,s.id,u(h.a.size())});
                        }
                        h.a.back().width+=s.width;
                        log.push_back({s.first,s.width,u(h.a.size()-1)});
                        if(track-s.first<s.width){
                            assert(wanted!=none&&depth[wanted]>=depth[f.at]);
                            pin={j,deleted+(track-s.first),pin.shift+depth[wanted]-depth[f.at]};
                            wanted=none;track=none;
                        }
                        deleted+=s.width;
                    }
                }
                z.past=h.a.size();
                assert(z.width==deleted&&tree.count()==digit);
                frames.pop_back();
            }
            assert(tree.count()==0);
        }
        assert(wanted==none);
        bill.tree_peak=tree.peak;
        bill.memory=last.size()*4+frames.capacity()*sizeof(Anchor);
    }
    template<class Notify>void stitch(Notify&note){
        sort(log.begin(),log.end(),[](Record a,Record b){return a.first<b.first;});
        if(many)many->apply(log,map,depth,h);
        u rank=0;
        for(auto x:log){assert(x.first==rank);rank+=x.width;}
        assert(rank==h.mass);
        u pos=0;
        for(auto&q:first)if(q!=none){
            while(pos<log.size()&&log[pos].first<q)++pos;
            assert(pos<log.size()&&log[pos].first==q);q=pos;
        }
        for(u j=0;j<g.v.size();j++)if(map[j]!=none){
            auto&x=g.v[j];auto&z=h.v[map[j]];
            z.out=z.end=h.r.size();u addr=z.base;
            for(u i=x.out;i<x.end;i++){
                auto p=g.r[i];
                if(p.id==def[j])continue;
                auto&cursor=first[p.id];
                while(p.width){
                    auto&r=log[cursor];
                    assert(r.width&&h.a[r.id].old==p.id);
                    u w=min(p.width,r.width);h.emit(z,r.id,w);
                    note(g.a[p.id],h.a[r.id],addr,w);addr+=w;
                    r.width-=w;p.width-=w;if(!r.width)++cursor;
                }
            }
            assert(addr==z.base+z.width);
        }
        for(auto x:log)assert(x.width==0);
    }
};
}
