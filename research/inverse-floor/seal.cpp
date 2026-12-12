#include "seal.hpp"
using namespace sealed;
struct CheckSeal{
    Certifier c;
    Cyclic compare;
    std::ofstream wire,table;
    Index idx;
    void tiny(){
        u validated=0,queries=0;
        for(u k:{2u,3u})for(u n=1,m=k;n<=(k==2?14u:9u);n++,m*=k){
            V<layers::Input> r;
            Bytes v(n);
            for(u x=0;x<m;x++){
                r.clear();
                for(u j=0,y=x;j<n;j++,y/=k){
                    u q=y%k,b=q==0?0:q==1?10:48;
                    if(!j||v[j-1]!=b)r.push_back({1,b});else r.back().length++;
                    v[j]=b;
                }
                compare.fill(r);
                auto&d=c.d;d.make(r,idx);
                assert(d.count==compare.d.size());
                std::array<u,256> f{};u hits=0;
                for(u j=0;j<=n;j++){
                    assert(d.prefix(f)==hits);queries++;
                    if(j<n){f[v[j]]++;hits+=compare.has(j);}
                }
                Cover z;
                if(d.certify(r,n,n,z)){
                    for(u j=0;j<n;j++)assert(z.hits(j)==compare.has(j));
                    validated++;
                }
            }
        }
        std::cerr<<queries<<" independent prefix tests, "<<validated<<" accepted covers\n";
    }
    void test(u i,const Block&z){
        auto r=from(z);c.run(r,z.p);
        auto&d=c.d;auto&v=c.cut;
        compare.fill(r);
        assert(d.count==compare.d.size()&&d.count==v.width());
        for(u x:compare.d)assert(v.hits(x)&&x<c.maker.a);
        auto&b=c.final;
        b.save(wire,i,z.n,z.crc);
        for(u x:{v.low.right,v.upper.left,v.upper.right}){
            assert(x<=22500);auto t=std::uint16_t(x);table.write((const char*)&t,2);assert(table);
        }
        std::cout<<i;
        for(u x:{z.n,u(r.size()),d.stored,d.cells,d.capacity(),d.requested,d.count,v.low.right,v.upper.left,v.upper.right})std::cout<<'\t'<<x;
        for(auto x:{c.init,c.cert,c.order,c.resid,c.finish})std::cout<<'\t'<<x;
        std::cout<<'\n';
    }
};
int main(int argc,char**argv){
    assert(argc==4);CheckSeal s;s.tiny();
    s.wire.open(argv[2],std::ios::binary);s.table.open(argv[3],std::ios::binary);
    std::cout<<"i\tn\truns\tspan\tcells\tcapacity\tconsult\tcount\tfirst\tsecond\tend\tinit\tcert\torder\tresid\tfinish\n";
    each(argv[1],[&](u i,const Block&z,const Lap&,const Bytes&){s.test(i,z);});
}
