#include "signature.hpp"
#include <set>
using namespace signature;
struct PathStats{
    u pairs=0,links=0,self=0,following=0,level=0,largest=0,terms=0,components=0,root=0;
    void count(Square&s){
        for(u i=0;i<s.groups.size();i++){
            auto&g=s.groups[i];bool nontrivial=false;
            for(u j=0;j<g.width;j++){
                auto v=s.path(g.start+j);
                if(v.depth)following++;
                nontrivial|=v.depth!=0;
                level=std::max(level,v.depth);
            }
            links+=nontrivial;
        }
        for(auto&e:s.tie){
            auto z=e.target.size();pairs+=z*(z-1)/2;
            terms+=e.depth>0;self+=e.a==e.b;
        }
        // The unresolved components here are small. Condense
        // by reachability on the graph of remaining groups.
        std::set<std::pair<u,u>> see;
        for(auto&e:s.tie)if(s.groups[e.b].pending)see.insert({e.a,e.b});
        for(auto x:s.deferred)for(auto y:s.deferred)for(auto z:s.deferred)
            if(see.contains({y,x})&&see.contains({x,z}))see.insert({y,z});
        for(auto x:s.deferred)if(see.contains({x,x})){
            bool first=true;u size=0;
            for(auto y:s.deferred)if(see.contains({x,y})&&see.contains({y,x})){
                first&=x<=y;size++;
            }
            root++;if(first)components++;largest=std::max(largest,size);
        }
    }
};
void seven(const Delivery&d){
    Square s;s.init(d,2);
    auto j=s.deferred.at(0);auto&g=s.groups[j];assert(g.width==7);
    for(auto mode:{1u,2u}){
        s.observation=mode;
        auto at=g.start&15;
        auto t=d.s[g.h];reorder::Hidden f;f.unpack(t.header(),t);
        for(u i=0;i<5040;i++){
            g.digit=i;s.assign(j,s.id);
            for(u x=g.start;x<g.start+7;x++)t.a[s.id[x]&15]=s.id[s.to[x]];
            assert(f.pathrank(t,at,at+7,g.h,mode)==i);
        }
        std::cerr<<"seven, mode "<<mode<<" all 5040 digits carried\n";
    }
}
int main(int argc,char**argv){
    assert(argc==2);std::ifstream in(argv[1],std::ios::binary);
    Delivery d;Square s;
    std::cout<<"i\tmode\tgroups\tarcs\tpairs\tself\tpaths\tsteps\tdepth\tterms\tstuck\tcycle\tscc\tlargest\tties\tsize\tsolutions\tfirst\trounds\thit\n";
    for(u i=0;i<431;i++){
        d.load(in,i);
        if(i==376)seven(d);
        for(u h=0;h<3;h++){
            s.observation=h;s.init(d,2);
            PathStats z;z.count(s);
            if(h)assert(!z.self);
            wide yes=0,first=s.size;V<wide> attempt;
            wide v=0;bool found=false;
            while(std::find(attempt.begin(),attempt.end(),v)==attempt.end()){
                attempt.push_back(v);
                if(s.trial(v)){found=true;break;}
                v=s.signature();assert(v<s.size);
            }
            assert(s.size<=2000000);
            for(wide j=0;j<s.size;j++)if(s.trial(j)){yes++;first=std::min(j,first);}
            if(found)assert(yes);
            std::cout<<i;
            for(u x:{h,u(s.groups.size()),u(s.tie.size()),z.pairs,z.self,z.links,z.following,z.level,z.terms,u(s.deferred.size()),z.root,z.components,z.largest,u(s.unknown.size())})
                std::cout<<'\t'<<x;
            std::cout<<'\t'<<s.size<<'\t'<<yes<<'\t'<<first<<'\t'<<attempt.size()<<'\t'<<found<<'\n';
        }
    }
    assert(in.peek()==EOF);
}
