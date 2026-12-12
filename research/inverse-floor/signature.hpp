#pragma once
#include "powers.hpp"
namespace signature{
using namespace powers;
struct GroupPower{
    u h=0,start=0,width=0,index=0;
    wide digit=0;
    bool pending=false;
    V<u> release;
    u need=0;
};
struct Field{
    u line=0,bits=0;
    wide key=0,limit=0;
    V<u> pieces;
};
struct Tie{
    u a=0,b=0;
    V<u> target;
    u depth=0;
};
struct Square{
    V<GroupPower> groups;
    V<Field> fields;
    V<u> to,id;
    V<int> owner;
    V<Tie> tie,unknown;
    V<u> stack,deferred,open;
    u power=0,observation=0;
    wide size=0;
    void init(const Delivery&d,u step){
        power=step;
        owner.assign(d.n,-1);id.resize(d.n);std::iota(id.begin(),id.end(),0u);
        to.resize(d.n);
        for(u i=0;i<d.m;i++)to[d.cursor[i]]=d.cursor[(i+step)%d.m];
        fields.clear();groups.clear();
        for(u h=0;h<d.s.size();h++){
            auto&s=d.s[h];auto tag=s.header();if((tag&255)<248)continue;
            reorder::Hidden f;f.unpack(tag,s);
            auto w=f.explicit_bits(f.prefix);
            if(w<=f.bits())continue;
            assert(w-f.bits()<=44);
            auto index=u(fields.size());
            fields.push_back({h,w-f.bits(),0,0,{}});
            auto&v=fields.back();wide place=1;
            for(u i=0;i<f.t;i++){
                auto a=f.offset[i],b=f.offset[i+1];
                if(b==a+1)continue;
                auto r=u(groups.size());
                v.pieces.push_back(r);
                u first=h*16+a;
                auto digit=f.rank(s,a,b);
                groups.push_back({h,first,b-a,index,digit,false,{},0});
                v.key+=digit*place;place*=fact(b-a);
                for(u j=a;j<b;j++)owner[h*16+j]=int(r);
            }
            v.limit=place;
            assert(v.limit==f.variants&&v.key<(1ULL<<v.bits));
        }
        connect();
    }
    PathKey path(u x)const{
        PathKey a;
        a.target=to[x];
        while(observation&&(x>>4)==(a.target>>4)){
            int i=owner[a.target];
            if(observation==1&&i!=owner[x])break;
            u tag=i<0?a.target:groups[i].start;
            assert(a.depth<15);a.depth++;a.shape=a.shape*16+(tag&15);
            a.target=to[a.target];
        }
        return a;
    }
    void connect(){
        tie.clear();unknown.clear();stack.clear();deferred.clear();open.clear();
        for(u j=0;j<groups.size();j++){
            auto&g=groups[j];auto a=g.start;
            PathKey key[16];
            for(u x=0;x<g.width;x++)key[x]=path(a+x);
            for(u x=0;x<g.width;x++){
                auto t=owner[key[x].target];if(t<0)continue;
                auto same=[&](u i){
                    return key[i].depth==key[x].depth&&key[i].shape==key[x].shape&&owner[key[i].target]==t;
                };
                bool earlier=false;
                for(u z=0;z<x;z++)earlier|=same(z);
                if(earlier)continue;
                Tie e{j,u(t),{},key[x].depth};
                for(u z=x;z<g.width;z++)if(same(z))e.target.push_back(key[z].target);
                if(e.target.size()<2)continue;
                std::sort(e.target.begin(),e.target.end());
                assert(std::adjacent_find(e.target.begin(),e.target.end())==e.target.end());
                tie.push_back(e);groups[e.b].release.push_back(j);g.need++;
            }
            if(!g.need)stack.push_back(j);
        }
        for(u j=0;j<stack.size();j++){
            auto i=stack[j];assign(i,id);
            for(auto m:groups[i].release)if(!--groups[m].need)stack.push_back(m);
        }
        for(u j=0;j<groups.size();j++)if(groups[j].need){
            auto&g=groups[j];g.pending=true;deferred.push_back(j);open.push_back(g.index);
        }
        std::sort(open.begin(),open.end());
        open.erase(std::unique(open.begin(),open.end()),open.end());
        size=1;
        for(auto&e:tie)if(groups[e.b].pending){
            assert(groups[e.a].pending);
            if(e.depth){
                // A comparison after following a shared internal shape
                // is part of the direct comparison of its last group.
                bool found=false;
                for(auto&f:tie)if(f.depth==0&&f.b==e.b&&
                    std::includes(f.target.begin(),f.target.end(),e.target.begin(),e.target.end()))
                        found=true;
                assert(found);
                continue;
            }
            auto r=fact(e.target.size());
            if(size>~wide(0)/r)size=~wide(0);
            else size*=r;
            unknown.push_back(e);
        }
    }
    static void permute(u*ord,u n,wide v){
        for(u a=0;a<n;a++){
            wide unit=fact(n-1-a);
            u j=u(v/unit);v%=unit;
            assert(a+j<n);
            u x=ord[a+j];
            for(;j;j--)ord[a+j]=ord[a+j-1];
            ord[a]=x;
        }
        assert(!v);
    }
    void put(u idx,wide x){
        auto&f=fields[idx];
        assert(x<f.limit&&(x&((1ULL<<f.bits)-1))==f.key);
        for(u a:f.pieces){
            auto&g=groups[a];auto l=fact(g.width);
            g.digit=x%l;x/=l;
        }
        assert(!x);
    }
    void assign(u j,const V<u>&ref){
        auto&g=groups[j];u ord[16];PathKey key[16];
        for(u k=0;k<g.width;k++){
            auto x=g.start+k;u z=k;
            key[k]=path(x);key[k].target=ref[key[k].target];
            while(z&&key[ord[z-1]-g.start]>key[k]){ord[z]=ord[z-1];z--;}
            ord[z]=x;
        }
        permute(ord,g.width,g.digit);
        for(u a=0;a<g.width;a++)id[ord[a]]=g.start+a;
    }
    wide signature()const{
        wide v=0,unit=1;
        for(auto&e:unknown){
            auto&pos=e.target;auto n=u(pos.size());
            wide rank=0;
            for(u i=0;i<n;i++){
                u k=0;
                for(u j=i+1;j<n;j++)k+=id[pos[j]]<id[pos[i]];
                rank=rank*(n-i)+k;
            }
            v+=unit*rank;unit*=fact(n);
        }
        return v;
    }
    // The relative ranks in each target subset identify a
    // chamber. Each chamber has an extension by disjointness.
    void tentative(wide which){
        for(auto&e:unknown){
            auto&pos=e.target;u n=pos.size(),temp[16];
            std::copy(pos.begin(),pos.end(),temp);
            auto m=fact(n);permute(temp,n,which%m);which/=m;
            for(u r=0;r<n;r++)id[pos[r]]=temp[r];
        }
        assert(!which);
    }
    V<u> reference;
    bool trial(wide v){
        for(u h:deferred){
            auto&g=groups[h];
            std::iota(id.begin()+g.start,id.begin()+g.start+g.width,g.start);
        }
        tentative(v);
        assert(signature()==v);
        if(reference.size()!=id.size())reference.resize(id.size());
        // Freeze the target order, even for a self dependency.
        for(auto h:deferred){
            auto&g=groups[h];
            for(u x=g.start;x<g.start+g.width;x++){auto t=path(x).target;reference[t]=id[t];}
        }
        for(auto h:deferred)assign(h,reference);
        return signature()==v;
    }
};
}
