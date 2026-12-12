#pragma once
#include "condition.hpp"
namespace chains {
// At stack.back() the first still unserved terminal. Each stop
// contributes its own compact error interval exactly once.
struct Stops {
    const Net& g;
    Net h;
    Pin pin;
    V<u> def,depth,index,leaf;
    struct Atom{u stop,width;};
    struct Q{u id,stop,width;};
    V<Atom> stack,tmp;
    V<Q> table;
    V<Piece> stream;
    V<u> prev,served,order;
    uint64_t moves=0,added=0,atoms=0,tag_scans=0;
    u maxheight=0,maxdepth=0,hit=0;
    explicit Stops(const Net&n,Pin p):g(n),def(g.v.size(),none),depth(g.v.size()),index(g.v.size(),none),
        leaf(g.a.size(),none),prev(g.v.size(),none),served(g.v.size()){
        choose(); propagate(p); assemble();
    }
    void choose(){
        for(u i=0;i<g.a.size();++i){
            auto&e=g.a[i];u&d=def[e.from];
            if(d==none||e.width>g.a[d].width||(e.width==g.a[d].width&&e.key<g.a[d].key))d=i;
        }
        V<u> seen(g.v.size(),none);
        for(u i=0;i<g.v.size();i++)if(seen[i]==none){
            u j=i;
            while(seen[j]==none){seen[j]=i;j=g.a[def[j]].to;}
            if(seen[j]!=i)continue;
            u cut=j;
            for(u q=g.a[def[j]].to;q!=j;q=g.a[def[q]].to){
                auto a=g.a[def[q]].width,b=g.a[def[cut]].width;
                if(a<b||(a==b&&q<cut))cut=q;
            }
            def[cut]=none;
        }
        for(u j=0;j<g.v.size();++j){
            u w=g.v[j].width-(def[j]==none?0:g.a[def[j]].width);
            if(!w)continue;
            index[j]=h.v.size();h.v.push_back({h.mass,w,0,0,0,0});h.mass+=w;
        }
    }
    Atom take(u w){
        auto&z=stack.back();
        Atom val{z.stop,std::min(w,z.width)};
        if(!(z.width-=val.width))stack.pop_back();
        return val;
    }
    void enter(u j,Pin p){
        auto&v=g.v[j];
        if(index[j]!=none){
            tmp.clear();
            for(u i=v.out;i<v.end;++i){
                auto x=g.r[i];
                if(x.id!=def[j]){
                    if(!tmp.empty()&&tmp.back().stop==j)tmp.back().width+=x.width;
                    else {tmp.push_back({j,x.width});++added;}
                }else if(i+1!=v.end){
                    while(x.width){
                        auto y=take(x.width);++moves;
                        x.width-=y.width;
                        tmp.push_back(y);
                    }
                }
            }
            stack.insert(stack.end(),tmp.rbegin(),tmp.rend());
            maxheight=std::max(maxheight,u(stack.size()));
        }
        if(j==p.at){
            u i=stack.size(),q=p.pos;
            while(q>=stack[--i].width)q-=stack[i].width;
            u z=stack[i].stop;
            for(u k=i+1;k<stack.size();++k)if(stack[k].stop==z)q+=stack[k].width;
            tag_scans+=stack.size()-i;
            pin={index[z],served[z]+q,p.shift+depth[j]-depth[z]};
            assert(pin.at!=none&&pin.pos<h.v[pin.at].width);
        }
    }
    void consume(u id){
        auto&e=g.a[id];
        leaf[id]=stream.size();
        u w=e.width;
        while(w){
            auto [z,b]=take(w);w-=b;
            served[z]+=b;
            u&q=prev[z];
            if(q==none||table[q].id!=id){
                q=table.size();table.push_back({id,z,0});
                ++h.v[index[z]].past;
            }else ++hit;
            table[q].width+=b;
            stream.push_back({q,b});
        }
    }
    void propagate(Pin p){
        struct Frame{u at,next;};
        V<Frame> path;
        for(u r=0;r<g.v.size();++r)if(def[r]==none){
            enter(r,p);path.push_back({r,g.v[r].in});
            while(!path.empty()){
                auto&f=path.back();
                if(f.next==g.v[f.at].past){
                    u z=index[f.at];
                    if(z!=none){assert(served[f.at]==h.v[z].width);order.push_back(z);}
                    path.pop_back();continue;
                }
                u id=f.next++;
                auto&e=g.a[id];
                if(id!=def[e.from]){consume(id);continue;}
                depth[e.from]=depth[f.at]+e.len;
                enter(e.from,p);
                path.push_back({e.from,g.v[e.from].in});
                maxdepth=std::max(maxdepth,u(path.size()));
            }
            assert(stack.empty());
        }
        atoms=stream.size();
    }
    void assemble(){
        u n=0;
        for(u v:order){
            auto&z=h.v[v];u count=z.past;
            z.in=z.past=n;n+=count;
        }
        assert(n==table.size());
        h.a.resize(n);V<u> rename(n);
        for(u q=0;q<n;++q){
            auto [id,z,w]=table[q];auto&e=g.a[id];u j=index[z];
            auto&v=h.v[j];u slot=v.base;
            if(v.past>v.in){
                auto&last=h.a[v.past-1];slot=last.slot+last.width;
            }
            u t=v.past++;rename[q]=t;
            assert(depth[e.to]>=depth[z]);
            h.a[t]={index[e.from],j,w,e.len+depth[e.to]-depth[z],slot,id,t};
        }
        for(u j=0;j<g.v.size();++j)if(index[j]!=none){
            auto&v=g.v[j];auto&z=h.v[index[j]];
            z.out=z.end=h.r.size();
            for(u i=v.out;i<v.end;++i){
                auto x=g.r[i];
                if(x.id==def[j])continue;
                u&c=leaf[x.id];
                while(x.width){
                    auto&r=stream[c];u k=std::min(x.width,r.width);
                    h.emit(z,rename[r.id],k);
                    x.width-=k;if(!(r.width-=k))++c;
                }
            }
        }
        for(auto x:stream)assert(x.width==0);
    }
};
}
