#include "opcases.hpp"
using namespace operationcount;
int main(int argc,char**argv){
    assert(argc==3);
    Exercise e;e.all();
    auto f=load(argv[2]);Shape s;
    V<Twist> selected;u count=0;
    std::cout<<"block\tgroup\tops\taltops\tresets\tmarks\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        s.build(z,l);
        auto after=next_letter(z);
        for(auto&q:f[i]){
            selected.clear();
            for(u j:q.indices){
                Twist a;assert(Twist::make(z,l,after,j,a));selected.push_back(a);
            }
            auto n=s.joined(selected);count++;
            std::cout<<i;
            for(u v:{q.group,s.sum.back(),n,u(s.reset.size()),u(s.marks.size())})std::cout<<'\t'<<v;
            std::cout<<'\n';
        }
    });
    std::cerr<<"predictions "<<count<<'\n';
}
