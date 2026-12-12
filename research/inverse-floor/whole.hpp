#pragma once
#include "burst.hpp"
namespace burst {
// Natural last letter of the LF action at J is emitted even if
// its target interval does not lie in one tile.
struct Rule {
    u to=0,len=0,link=inf,tail=inf,phase=0;
};
struct Ref {u x,id,next;}; // x only in the audit
struct Use {u x,id;};
struct Passage {u begin,end,w,dst,v,a;};
struct Whole{
    const V<Part>& p;
    V<Rule> rules;
    V<u> page,stack;
    V<Ref> child;
    V<Use> direct;
    V<Passage> bands;
    u n=0,dirs=0,shift=0,failed=0,levels=0,used=0,final_gap=0,free_lookup=0;
    wide init=0,eval=0,chars=0;
    Whole(const Frame&f,u shift0=6):p(f.parts),rules(p.size()),n(f.n),shift(shift0){
        u id=0;
        for(u x=0;x<n;x+=1<<shift){
            while(p[id].from+p[id].w<=x)id++;
            page.push_back(id);
        }
    }
    u find(u x){
        u id=page[x>>shift];
        while(x>=p[id].from+p[id].w){id++;dirs++;}
        assert(x>=p[id].from);
        return id;
    }
    void start(u id){
        Rule&r=rules[id];
        assert(r.phase==0&&p[id].a<256);
        r={p[id].to,1,inf,inf,1};
        stack.push_back(id);levels=std::max(levels,u(stack.size()));
    }
    bool prepare(u id){
        if(rules[id].phase==2)return true;
        assert(stack.empty());start(id);
        for(;;){
            u i=stack.back();auto&r=rules[i];
            u j=find(r.to);
            auto b=p[j];
            if(b.a==256||b.w-(r.to-b.from)<p[i].w){
                if(b.a==256)final_gap++;
                r.phase=2;used++;init++;chars+=r.len;
                stack.pop_back();
                if(stack.empty())return true;
                i=stack.back();
                j=u(&r-rules.data());
            }else if(rules[j].phase==0){
                start(j);
                continue;
            }else if(rules[j].phase==1){
                assert(p[i].w==p[j].w);
                ++failed;return false;
            }
            Rule&top=rules[i];auto c=rules[j];assert(c.phase==2);
            assert(top.to>=p[j].from&&top.to-p[j].from+p[i].w<=p[j].w);
            u index=child.size();
            if(top.tail==inf)top.link=index;
            else child[top.tail].next=index;
            top.tail=index;
            child.push_back({top.to,j,inf});
            top.to=top.to-p[j].from+c.to;top.len+=c.len;
            assert(top.to+p[i].w<=n&&top.len<=n);
            init++;
        }
    }
    bool build(const Frame&f,bool eager){
        if(eager)for(u i=0;i<p.size();i++)if(p[i].a<256&&!prepare(i))return false;
        for(auto z:f.begin){
            u x0=z.from;
            while(x0<z.from+z.w){
                u x=x0,w=z.from+z.w-x0,at=direct.size();
                for(;;){
                    u k=find(x);auto b=p[k];eval++;
                    w=std::min(w,b.w-(x-b.from));
                    if(b.a==256){
                        bands.push_back({at,u(direct.size()),w,b.to+x-b.from,z.to+x0-z.from,z.a});
                        break;
                    }
                    if(!prepare(k))return false;
                    direct.push_back({x,k});x=rules[k].to+x-b.from;
                    assert(x<n&&direct.size()<=n);
                }
                x0+=w;
            }
        }
        assert(init==used+child.size()&&eval==direct.size()+bands.size());return true;
    }
    // Serial replay only for checking, including the internal translations.
    void expand(u k,u x,V<Use>&dst)const{
        struct Task{u k,x,next,at;};V<Task>s;
        auto add=[&](u id,u q){
            assert(q>=p[id].from&&q-p[id].from<p[id].w);
            assert(rules[id].phase==2);s.push_back({id,q,rules[id].link,u(dst.size())});
            dst.push_back({q,id});
        };
        add(k,x);
        while(!s.empty()){
            auto&t=s.back();
            if(t.next==inf){
                assert(t.at+rules[t.k].len==dst.size());
                s.pop_back();continue;
            }
            auto c=child[t.next];t.next=c.next;
            add(c.id,c.x+(t.x-p[t.k].from));
        }
    }
    void verify(const Frame&f,const Trace&t)const{
        assert(bands.size()==t.bands.size());V<Use>steps;
        // The subintervals owned by child instances plus the
        // subintervals used directly in the band traces must tile.
        struct Slice{u start,w;};
        V<Slice>a;
        for(u i=0;i<p.size();i++)if(p[i].a<256){
            auto r=rules[i];assert(r.phase==2);
            for(u y=r.link;y!=inf;y=child[y].next){
                auto c=child[y];a.push_back({c.x,p[i].w});
                assert(c.x>=p[c.id].from&&c.x+p[i].w<=p[c.id].from+p[c.id].w);
            }
        }else a.push_back({p[i].from,p[i].w});
        for(u i=0;i<bands.size();i++){
            auto b=bands[i];auto z=t.bands[i];
            assert(b.w==z.w&&b.v==z.v&&b.dst==z.dst&&b.a==z.a);
            steps.clear();
            for(u j=b.begin;j<b.end;j++){
                auto y=direct[j];a.push_back({y.x,b.w});expand(y.id,y.x,steps);
            }
            assert(steps.size()==z.end-z.begin);
            for(u j=0;j<steps.size();j++){
                auto x=t.path[z.begin+j];
                assert(steps[j].id==x.j&&steps[j].x==x.x);
            }
        }
        std::sort(a.begin(),a.end(),[](auto x,auto y){return x.start<y.start;});
        u end=0;
        for(auto z:a){assert(z.start==end&&z.w);end+=z.w;}
        assert(end==f.n);
    }
};
}
