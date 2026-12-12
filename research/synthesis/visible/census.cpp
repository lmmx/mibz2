#include "force.hpp"
using namespace exposed;
using std::cout;
int main(int argc,char** argv) {
    if(argc<2)return 1;
    cout<<"block,n,heads,rounds,on,off,free,groups,edges,through,largest,pairs,ononly,allfree\n";
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
        auto c=diag::read(stem(argv[1],i));Order d;d.load(c);
        Builder u(d);u.build(false,1);
        Mesh t(u);Model m(t);Reduction q(m);q.settle();q.split();
        cout<<i<<","<<m.n<<","<<m.size()<<","<<q.rounds<<","<<q.selected<<","<<q.fixed<<","<<q.free<<","<<q.groups.size()<<","<<q.edges<<","<<q.skipped<<","<<q.large<<","<<q.pairs<<","<<q.left.cost<<","<<q.right.cost<<"\n";
    }
}
