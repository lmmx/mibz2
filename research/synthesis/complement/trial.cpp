#include "residue.hpp"
using namespace rest;
using std::cout;
int main(int argc,char**argv) {
    if(argc<2)return 1;
    cout<<"block,k,mass,r,wide,heads,calls,narrow,leaves,n,hole,head_mass,active,whole,parts,wideparts,multi,roots,inner,bottom,nested,height,peak,span,probes,binary\n";
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++) {
        auto x=diag::read(stem(argv[1],i));
        Order a;a.load(x);
        for(int k:{1,2,4,8,16}) {
            Builder u(a);u.build(i%2,k);
            Residual r(u,k);r.build();r.audit();
            auto& q=r.q;auto& v=u.b;
            cout<<i<<","<<k<<","<<x.n<<","<<a.e.size()<<","<<a.e.size()-q.leaves<<","<<v.heads<<","<<v.calls<<","<<q.narrow<<","<<q.leaves<<","<<q.n<<","<<q.n-q.narrow<<","<<q.mass<<","<<q.active<<","<<q.whole<<","<<r.parts.size()<<","<<q.edge<<","<<q.multi<<","<<q.root<<","<<q.inner<<","<<q.bottom<<","<<q.nested<<","<<q.depth<<","<<q.peak<<","<<q.span<<","<<v.probes<<","<<v.binary<<"\n";
        }
    }
}
