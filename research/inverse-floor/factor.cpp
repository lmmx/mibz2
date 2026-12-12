#include "factor.hpp"
using namespace factor;
struct Item{
    u h,bits,full,tied,shape=0,need=0,comb=0;
    u base=0,t=0,prefix=0;
};
struct Permission{
    u id=0,item=0,group=0,missing=0;
    V<u> needed;
};
struct Audit{
    V<int> part;V<Item> a;V<Permission> p;V<u> q;
    factor::Source x;
    void run(u i){
        part.assign(x.n,-1);a.clear();p.clear();q.clear();
        for(u j=0;j<x.k.size();j++)if(x.k[j]){
            auto g=x.get(j);
            Code simple;if(simple.fit(g))continue;
            factor::Alphabet d;d.read(g);
            u prefix=d.t==2?0:simple.prefix;
            Item v{j,d.bits(),u(std::bit_width(d.variants)-1),0,d.shape_bits(),
                d.explicit_bits(prefix),d.subset_bits(prefix),u(p.size()),d.t,prefix};
            assert(d.t!=2||v.full+v.bits>=v.need);
            wide variants=d.variants;
            for(u t=0;t<d.t;t++){
                for(u l=d.offset[t];l<d.offset[t+1];l++){
                    auto h=g.a[l].id;part[h]=int(p.size());u same=1;
                    for(u k=d.offset[t];k<l;k++)same+=(x.to(g.a[k].id)>>4)==(x.to(h)>>4);
                    assert(variants%same==0);variants/=same;
                }
                p.push_back({j,u(a.size()),t,0,{}});
            }
            v.tied=u(std::bit_width(variants)-1);
            a.push_back(v);
        }
        u arcs=0;
        for(u l=0;l<p.size();l++){
            auto&s=p[l];auto g=x.get(s.id);factor::Alphabet d;d.read(g);
            for(u j=d.offset[s.group];j<d.offset[s.group+1];j++){
                int r=part[x.to(g.a[j].id)];
                if(r<0)continue;
                bool tied=false;
                for(u b=d.offset[s.group];b<j;b++)if(part[x.to(g.a[b].id)]==r)tied=true;
                if(tied){p[r].needed.push_back(l);s.missing++;arcs++;}
            }
            if(!s.missing)q.push_back(l);
        }
        for(u h=0;h<q.size();h++)for(auto y:p[q[h]].needed)if(!--p[y].missing)q.push_back(y);
        u debt=u(p.size()-q.size());
        std::cerr<<i<<'\t'<<a.size()<<'\t'<<p.size()<<'\t'<<arcs<<'\t'<<debt<<'\n';
        for(auto&v:a){
            u risk=0;for(u j=0;j<v.t;j++)risk+=p[v.base+j].missing!=0;
            std::cout<<i;
            for(u n:{v.h,u(x.k[v.h]),v.t,v.prefix,v.shape,v.bits,v.tied,v.full,v.need,v.comb,risk})
                std::cout<<'\t'<<n;
            std::cout<<'\n';
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);std::ifstream in(argv[1],std::ios::binary);Audit b;
    std::cerr<<"i\tlines\tgroups\tarcs\tunsolved\n";
    std::cout<<"i\th\tk\tt\tp\tshape\tbits\ttied\tfull\tneed\tcomb\trisk\n";
    for(u i=0;i<431;i++){b.x.load(in,i);b.run(i);}
    assert(in.peek()==EOF);
}
