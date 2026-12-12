#include "return.hpp"
using namespace layers;
struct Census{
    Index idx;
    V<u> length,terminal,front,todo,ids,direct,phi;
    struct Group{
        u lo,hi,steps,depth,starts=0; // continuing subinterval width = hi−lo−starts
        u width()const{return hi-lo;}
        u carry()const{return hi-lo-starts;}
    };
    V<Group> groups;
    struct CensusLine{
        wide expanded=0,bytes=0,pieces=0,front=0,exits=0,lit=0,changes=0,seeds=0;
    };
    void run(u i,const Block&z,const Lap&l){
        const auto n=z.n;const u a=(n+39)/40;
        length.assign(n,0);terminal.resize(n);
        idx.set(from(z));
        u steps=0;
        for(u y=0;y<a;y++){
            u x=y,d=0;
            do{
                x+=idx.tab[idx.locate(x)].add;
                assert(!length[x]);length[x]=++d;terminal[x]=y;steps++;
            }while(x>=a);
        }
        assert(steps==n);
        u height=*std::max_element(length.begin(),length.end());
        front.assign(height+1,0);
        for(auto x:length)++front[x];
        std::exclusive_scan(front.begin(),front.end(),front.begin(),0u);
        todo.resize(n);for(u k=0;k<n;k++)todo[front[length[k]]++]=k;
        // Dense semantic annotation only for testing and pricing partitions.
        ids.resize(n);groups.clear();groups.push_back({0,a,0,0});
        phi.resize(n);direct.resize(a);
        u old=~0u,prior=0;
        for(u x:todo){
            u y=l.psi[x],parent=y<a?0:ids[y];
            u key=(parent<<8)+z.l[y];
            if(key!=old){
                groups.push_back({x,x,0,length[x]});phi[groups.size()-2]=parent;
            }else assert(prior<terminal[x]);
            assert(groups.back().hi==x);
            groups.back().hi++;groups.back().starts+=x<a;
            prior=terminal[x];old=key;
            ids[x]=groups.size()-1;
            if(x<a)direct[terminal[x]]=x;
        }
        // Verify lex order by a recursive key: first letter, then
        // the start of the tail range (all starts in A precede non-A).
        u fresh=0,dict=0,unique=0,mixed=0,w=0,un=0,before=0;
        wide pk=0;
        for(u x=0;x<n;x++){
            auto y=l.psi[x];
            wide key=(wide(z.l[y])<<32)+(y<a?0:groups[ids[y]].lo+1);
            assert(x==0||((key==pk)==(ids[x]==ids[x-1])&&key>=pk));pk=key;
            if(x<a&&(!x||ids[x]!=ids[x-1])){
                auto h=groups[ids[x]];
                fresh++;dict+=h.depth;
                if(h.starts==1){unique+=h.depth;un++;}
                if(h.carry())mixed++;
            }
            if(x<a){
                if(!x||ids[direct[x]]!=ids[direct[x-1]])w++;
                else assert(direct[x-1]+1==direct[x]);
            }
        }
        assert(mixed<=1);
        u physical=0,joins=0,continued=0;
        for(auto&g:groups)if(g.carry()){
            u x=g.lo+g.starts;
            auto rr=idx.locate(g.hi-1)-idx.locate(x)+1;
            g.steps=rr;physical+=rr;continued++;
            if(x&&z.l[x]==z.l[x-1])joins++;
            before+=g.carry();
        }
        assert(before==n&&physical==z.runs.size()+joins);
        // The second ancestry: one seed for each small width
        // descent. Once shrunk, subsequent depths cannot widen.
        std::array<CensusLine,6> line{};
        for(u j=0;j<groups.size();j++){
            auto&g=groups[j];
            for(u q=0;q<line.size();q++){
                auto&h=line[q];u lim=q?1u<<(q-1):0;
                bool open=(!j||g.carry()>lim);
                if(open&&g.carry()){
                    h.expanded++;h.bytes+=g.carry();h.pieces+=g.steps;h.changes+=g.steps>1;
                }
                if(!j)continue;
                u par=phi[j-1];
                assert(par<j&&groups[par].carry()>=g.width());
                if(!par||groups[par].carry()>lim){
                    h.exits+=g.starts;
                    if(!open&&g.carry()){
                        h.seeds++;h.front+=g.carry();
                    }
                }
                if(!open)h.lit+=g.carry();
            }
        }
        assert(line[0].pieces==physical);
        std::cout<<i;
        for(u v:{n,u(z.runs.size()),a,height,u(groups.size()-1),continued,physical,joins,fresh,w,dict,un,unique,mixed})std::cout<<'\t'<<v;
        for(auto h:line){
            assert(h.exits+h.front==a&&h.lit+h.bytes==n);
            for(auto v:{h.expanded,h.bytes,h.pieces,h.exits,h.seeds,h.front,h.lit,h.changes})std::cout<<'\t'<<v;
        }
        std::cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    Census c;
    std::cout<<"i\tn\truns\ta\tdepth\tclasses\tactive\tpieces\tjoins\twords\tderived\tdictionary\tunique\tliterals\tmixed";
    for(u d:{0u,1u,2u,4u,8u,16u})for(auto k:{"expanded","raw","translations","exits","seeds","roots","residual","changes"})std::cout<<'\t'<<k<<d;
    std::cout<<'\n';
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){c.run(i,z,l);});
}
