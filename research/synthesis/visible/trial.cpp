#include "image.hpp"
#include <fstream>
using namespace exposed;
using std::cout;
int main(int argc,char**argv){
    if(argc<3)return 1;
    cout<<"block,n,paid,links,labels,bank,outer,inline_names,interior,least,closed,bits,bytes\n";
    for(int i=0;i<(argc>3?atoi(argv[3]):431);i++){
        auto file=stem(argv[1],i);
        auto col=diag::read(file);
        Order q;q.load(col);Builder u(q);u.build(false,1);
        Mesh t(u);Model m(t);Reduction h(m);h.settle();
        vector<int> ix;
        for(int j=0;j<m.size();j++)if(h.lo[j]!=h.hi[j])ix.push_back(j);
        Bytes y=h.lo;
        std::ifstream f(stem(argv[2],i)+".cert");
        Price price;int k;
        assert(f>>price>>k);
        for(int a=0,j;a<k;a++){
            assert(f>>j);
            assert(!y.at(ix.at(j)));y[ix.at(j)]=1;
        }
        auto z=m.apply(y);
        assert(z.cost==price);
        Image img;img.compile(u,t,y,z);
        auto v=img.read();auto ref=diag::file(file+".block");
        assert(v&&v->size()==ref.size()-4&&std::equal(v->begin(),v->end(),ref.begin()+4)&&crc(*v)==col.crc);
        auto closed=t.optimum({});
        assert(closed.first.score({})>=price);
        cout<<i<<","<<col.n<<","<<price<<","<<z.n<<","<<z.tags<<","<<z.bank<<","<<img.head<<","<<img.hidden<<","<<img.interior<<","<<img.shortest<<","<<closed.first.score({})<<","<<img.bits<<","<<v->size()<<"\n";
    }
}
