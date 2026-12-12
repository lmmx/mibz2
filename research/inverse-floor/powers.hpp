#pragma once
#include "just.hpp"
#include <tuple>
namespace powers{
using namespace just;
struct Comparison{
    u power,from,to;
    auto operator<=>(const Comparison&)const=default;
};
struct Stats{
    u pairs=0,edges=0,stuck=0,level=0;
};
struct Spectrum{
    using Edge=std::pair<u,u>;
    V<int> label;
    V<V<u>> positions;
    V<Comparison> terms;
    V<Stats> spectrum;
    u n=0,groups=0,count=0;
    wide moment=0;
    void init(const Delivery&d){
        n=d.m;label.assign(n,-1);positions.clear();
        V<u> at(d.n,~0u);
        for(u j=0;j<n;j++){
            auto x=d.cursor[j];assert(at[x]==~0u);at[x]=j;
        }
        for(u h=0;h<d.s.size();h++){
            auto&line=d.s[h];auto tag=line.header();
            if((tag&255)<248)continue;
            reorder::Hidden f;f.unpack(tag,line);
            if(f.bits()>=f.explicit_bits(f.prefix))continue;
            for(u t=0;t<f.t;t++){
                if(f.offset[t+1]==f.offset[t]+1)continue;
                u id=positions.size();positions.emplace_back();
                for(u j=f.offset[t];j<f.offset[t+1];j++){
                    auto i=at.at(16*h+j);assert(i<n);
                    positions.back().push_back(i);assert(label[i]<0);label[i]=int(id);
                }
            }
        }
    }
    u direct(u k)const{
        u pairs=0;
        for(auto&v:positions)for(u a=0;a<v.size();a++){
            int x=label[(v[a]+k)%n];if(x<0)continue;
            for(u b=0;b<a;b++)pairs+=label[(v[b]+k)%n]==x;
        }
        return pairs;
    }
    void solve(){
        groups=positions.size();count=0;
        V<V<Edge>> lag(n);
        for(u h=0;h<groups;h++){
            count+=positions[h].size();
            for(auto a:positions[h])for(auto b:positions[h])if(a!=b)
                lag[(n+b-a)%n].push_back({a,h});
        }
        moment=0;terms.clear();
        // Equal directed differences superimpose under exactly
        // one shift. Record every pair, including coincidences.
        for(auto&v:lag){
            moment+=v.size()*v.size();
            for(auto [a,h]:v)for(auto [b,k]:v)
                terms.push_back({(n+b-a)%n,h,k});
        }
        assert(!(moment&1)&&terms.size()==moment);
        std::sort(terms.begin(),terms.end());
        spectrum.assign(n,Stats{0,0,0,u(groups>0)});
        V<u> degree(groups),path(groups,1),queue,vertices;
        V<V<u>> wake(groups);
        Bytes present(groups,0);
        for(u j=0;j<terms.size();){
            u p=terms[j].power;auto&s=spectrum[p];
            vertices.clear();queue.clear();
            auto use=[&](u i){if(!present[i]){vertices.push_back(i);present[i]=1;}};
            while(j<terms.size()&&terms[j].power==p){
                auto term=terms[j];u m=j;
                while(j<terms.size()&&terms[j]==term)j++;
                assert((j-m)%2==0);
                s.pairs+=(j-m)/2;s.edges++;
                auto x=term.from,y=term.to;
                use(x);use(y);
                degree[x]++;wake[y].push_back(x);
            }
            for(u x:vertices)if(degree[x]==0)queue.push_back(x);
            for(u a=0;a<queue.size();a++){
                auto x=queue[a];s.level=std::max(s.level,path[x]);
                for(u y:wake[x]){
                    path[y]=std::max(path[y],path[x]+1);
                    if(!--degree[y])queue.push_back(y);
                }
            }
            s.stuck=vertices.size()-queue.size();
            for(u x:vertices){wake[x].clear();degree[x]=0;path[x]=1;present[x]=0;}
        }
        wide total=0;
        for(u i=0;i<n;i++){
            auto&a=spectrum[i];auto&b=spectrum[(n-i)%n];
            assert(a.pairs==b.pairs&&a.edges==b.edges);
            assert(bool(a.stuck)==bool(b.stuck));
            if(!a.stuck)assert(a.level==b.level);
            total+=a.pairs;
        }
        assert(moment==total*2);
    }
};
}
