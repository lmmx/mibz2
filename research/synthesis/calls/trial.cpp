#include "forward.hpp"
using namespace calls;
using std::cout;
int main(int argc,char**argv) {
    if(argc<2)return 1;
    cout<<"block,n,arcs,layers,heads,root,links,calls,initial,interior,same,front,back,middle,binary,displaced,span,peak,longest,degree,depth\n";
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
        Column c=diag::read(stem(argv[1],i));
        Order d;d.load(c);
        Builder u(d);u.build(i%2);u.cover();u.verify(c);
        auto& b=u.b;
        cout<<i<<","<<c.n<<","<<d.e.size()<<","<<b.widths<<","<<b.heads<<","<<b.root<<","<<b.links<<","<<b.calls<<","<<b.initial<<","<<b.partial<<","<<b.same<<","<<b.front<<","<<b.tail<<","<<b.middle<<","<<b.binary<<","<<b.displaced<<","<<b.extent<<","<<b.peak<<","<<b.hmax<<","<<b.count<<","<<b.depth<<"\n";
    }
}
