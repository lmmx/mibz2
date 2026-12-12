#pragma once
// A k-level graph built only from the ends of compacted (k-1)-level
// paths. Linked records represent distinct (k+1)-words without overlap.
#include "branch.hpp"
namespace junction {
using namespace branch;
// Low 24 bits of key hold the first rank, high 8 bits the letter there.
struct Record{
    u key,link;
    u rank()const{return key&0x00ffffffu;}
    byte_t first()const{return byte_t(key>>24);}
};
struct Path{
    u head,tail,length,width;
    u from,to;
};
struct Junction{
    u lo,hi,left,right;
    u in,past,out,end;
    u count()const{return hi-lo;}
    u indeg()const{return past-in;}
    u outdeg()const{return end-out;}
};
struct Shape{
    V<Junction> v;
    V<Path> e;
    V<u> in,out;
    u mass=0;
    void clear(){
        v.clear();e.clear();in.clear();out.clear();mass=0;
    }
    size_t bytes()const{
        return v.size()*sizeof(Junction)+e.size()*sizeof(Path)+(in.size()+out.size())*4;
    }
};
struct Temp{
    u lo,hi,left=none,right=none;
    u in=0,out=0,successor=none,keep=none,start=0,end=0,cursor=0;
    u size()const{return hi-lo;}
};
struct Segment{u first,last;};
struct Bin{u id,n;};
struct Stock{
    V<Temp> site;
    V<Path> path;
    V<Segment> end;
    V<u> last;
    V<Bin> tmp;
    array<u,256> old{},rem{},mark{},hist{};
    V<byte_t> flags;
    void clear(){
        site.clear();path.clear();end.clear();last.clear();flags.clear();
    }
    size_t bytes()const{
        return sizeof(*this)+site.size()*sizeof(Temp)+path.size()*sizeof(Path)+end.size()*sizeof(Segment)+last.size()*4+flags.size()+tmp.size()*sizeof(Bin);
    }
};
struct Work{
    u endpoints=0,parts=0,scan=0,continued=0,joins=0,both=0,junction_mass=0;
};
struct Compact{
    V<Strip> l;
    V<Record> rows;
    V<Path> closed;
    Shape g,aux;
    Stock st;
    Work work;
    u n=0,k=0,d=1;
    u delta()const{return u(rows.size())-d;}
    explicit Compact(const V<u>&runs){
        array<u,256> c{};
        for(u p:runs){
            u w=p>>8;byte_t a=byte_t(p);
            assert(w);
            l.push_back({n,n+w,a});n+=w;c[a]+=w;
        }
        assert(n>0&&n<(1u<<24));
        u r=0;
        for(u a=0;a<256;++a)if(c[a]){
            u id=rows.size();
            rows.push_back({r|(a<<24),none});
            g.e.push_back({id,id,1,c[a],0,0});
            g.out.push_back(id);g.in.push_back(id);
            r+=c[a];
        }
        u h=rows.size();
        if(h==1){closed.push_back({0,0,1,n,none,none});g.clear();}
        else{
            g.v.push_back({0,n,0,u(l.size()-1),0,h,0,h});g.mass=n;
        }
        assert(r==n);
    }
    u fresh(u rank,u w){
        u i=st.site.size();
        st.site.push_back({rank,rank+w});
        return i;
    }
    void part(Path p){
        u i=st.path.size();
        assert(p.width&&p.length);
        ++st.site[p.to].in;
        auto&v=st.site[p.from];
        ++v.out;v.successor=i;
        st.path.push_back(p);
    }
    void retain(){
        // Save every endpoint BEFORE recycling even one head. The record
        // of a single-step path names both of its endpoints at this depth.
        for(auto e:g.e){
            u a=fresh(rows[e.head].rank(),e.width),z=a;
            if(e.length>1){
                z=fresh(rows[e.tail].rank(),e.width);
                u q=rows[e.head].link;
                assert(q!=none);
                part({q,e.tail,e.length-1,e.width,a,z});
                ++work.continued;
            }
            st.end.push_back({a,z});
        }
        work.endpoints=st.site.size();
    }
    void cross(u site,u edge,u n){
        auto old=g.e[edge];
        u id=st.end[edge].first;
        auto&target=st.site[id];
        u p=target.lo+target.cursor;
        assert(n&&p+n<=target.hi);
        auto key=(rows[old.head].key&0xff000000u)|p;
        u at=old.head;
        if(!target.cursor)rows[at]={key,none};
        else {at=rows.size();rows.push_back({key,none});}
        target.cursor+=n;
        part({at,at,1,n,site,id});
    }
    void pairs(const Junction&v){
        auto&s=st;
        auto site=[&](u i){return s.end[g.in[i]].last;};
        if(v.outdeg()==1){
            for(u j=v.in;j<v.past;j++){
                u x=site(j);cross(x,g.out[v.out],s.site[x].size());
            }
            return;
        }
        if(v.indeg()==1){
            u x=site(v.in);s.site[x].left=v.left;s.site[x].right=v.right;
            for(u i=v.out;i<v.end;i++){
                u y=g.out[i];cross(x,y,g.e[y].width);
            }
            return;
        }
        ++work.both;work.junction_mass+=v.count();
        u wide=v.in;
        for(u i=v.in+1;i<v.past;i++)if(s.site[site(i)].size()>s.site[site(wide)].size())wide=i;
        s.tmp.clear();
        for(u i=v.out;i<v.end;i++){
            u y=g.out[i];auto&e=g.e[y];
            u a=rows[e.head].first();s.old[a]=y;s.rem[a]=e.width;
        }
        auto slice=[&](Temp&x){
            u count=0;
            for(u h=x.left;h<=x.right;h++){
                auto z=l[h];
                if(!s.hist[z.a])s.mark[count++]=z.a;
                s.hist[z.a]+=min(x.hi,z.last)-max(x.lo,z.first);
                ++work.scan;
            }
            x.start=s.tmp.size();
            for(u j=0;j<count;j++){
                u a=s.mark[j],m=s.hist[a];s.hist[a]=0;
                assert(m&&s.rem[a]>=m);s.rem[a]-=m;
                s.tmp.push_back({s.old[a],m});
            }
            x.end=s.tmp.size();
        };
        // A site can be a head and a tail. Its incoming allocation
        // cursor must survive computing the outgoing child ranges.
        u left=v.left,right=v.right;
        for(u i=v.in;i<wide;i++){
            auto&x=s.site[site(i)];
            x.left=left;
            while(l[left].last<x.hi)++left;
            x.right=left;
            slice(x);if(l[left].last==x.hi)++left;
        }
        for(u i=v.past-1;i>wide;i--){
            auto&x=s.site[site(i)];
            x.right=right;
            while(l[right].first>x.lo)--right;
            x.left=right;
            slice(x);if(l[right].first==x.lo)--right;
        }
        auto&x=s.site[site(wide)];
        x.left=left;x.right=right;
        x.start=s.tmp.size();
        for(u i=v.out;i<v.end;i++){
            u y=g.out[i];u w=s.rem[rows[g.e[y].head].first()];
            if(w)s.tmp.push_back({y,w});
        }
        x.end=s.tmp.size();
        for(u j=v.in;j<v.past;j++){
            u x=site(j);
            for(u h=s.site[x].start;h<s.site[x].end;h++){
                auto entry=s.tmp[h];cross(x,entry.id,entry.n);
            }
        }
    }
    void prune(){
        auto&s=st;
        aux.clear();
        u ii=0,oo=0;
        for(auto&x:s.site){
            assert(x.in&&x.out);
            if(x.out==1&&x.in==1)continue;
            if(x.out>1)assert(x.left!=none&&x.right!=none);
            x.keep=aux.v.size();
            aux.v.push_back({x.lo,x.hi,x.left,x.right,ii,ii,oo,oo});
            aux.mass+=x.size();ii+=x.in;oo+=x.out;
        }
        assert(ii==oo);
        aux.in.resize(ii);aux.out.resize(oo);
        s.flags.assign(s.path.size(),0);
        s.last.assign(s.path.size(),none);
        auto walk=[&](u i,bool freeze){
            Path p=s.path[i];
            u id=i;
            assert(!s.flags[i]);s.flags[i]=1;
            while(s.site[p.to].keep==none){
                id=s.site[p.to].successor;
                if(freeze&&id==i)break;
                auto z=s.path[id];
                assert(z.width==p.width&&!s.flags[id]);
                s.flags[id]=1;
                rows[p.tail].link=z.head;p.tail=z.tail;
                p.length+=z.length;p.to=z.to;
                ++work.joins;
            }
            p.from=s.site[p.from].keep;
            p.to=s.site[p.to].keep;
            assert(rows[p.tail].link==none);
            if(freeze){assert(p.from==none&&p.to==none);closed.push_back(p);return;}
            assert(p.from!=none&&p.to!=none);
            auto &x=aux.v[p.from];
            s.last[id]=aux.e.size();
            aux.out[x.end++]=aux.e.size();aux.e.push_back(p);
        };
        for(u i=0;i<s.path.size();i++)if(s.site[s.path[i].from].keep!=none)walk(i,false);
        for(u i=0;i<s.path.size();i++)if(!s.flags[i])walk(i,true);
        // Terminal parts were created in arrival order at any fixed
        // vertex. Record the enclosing final path in exactly this order.
        for(auto id:s.last)if(id!=none){
            auto&v=aux.v[aux.e[id].to];aux.in[v.past++]=id;
        }
        assert(aux.e.size()==aux.out.size());
        swap(g,aux);
    }
    void lift(){
        work={};st.clear();
        u old_d=rows.size(),a=delta();
        retain();
        for(auto&v:g.v)pairs(v);
        work.parts=st.path.size();
        assert(work.endpoints<=6*a&&work.parts==work.endpoints+rows.size()-old_d);
        prune();
        d=old_d;k++;
        assert(g.v.size()<=2*delta()&&g.e.size()<=3*delta()&&rows.size()<=n);
    }
};
}
