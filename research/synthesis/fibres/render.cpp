#include "render.hpp"
using namespace fibre;
using std::cout;
int main(int ac,char**av){
    assert(ac>2);
    cout<<"block,width,flexible,equal,quartet,bits,held,arcs,asked,unknown,pieces,table,rows,bytes,long32,long128,long512,min,max,groups,nodes\n"<<std::setprecision(13);
    for(int i=0;i<431;i++){
        Block b(av[1],i);
        Tape t(b);
        Truth g(stem(av[1],i));
        for(int j=2;j<ac;j++){
            int w=atoi(av[j]);
            Prepare s(b,t,w);s.guard(g);
            Bytes data;vector<Slice> parts;
            s.render(data,parts);
            s.verify(g,data,parts);
            cout<<i<<","<<w<<",";s.z.show(cout);cout<<"\n";
        }
        cout.flush();
    }
}
