#include "clause.hpp"
int main(int argc,char**argv){
    assert(argc==4);
    Clause g;g.init(argv[1],std::stoul(argv[2]),std::stoul(argv[3]));
    auto m=g.greedy();
    for(u i=0;i<m.size();i++)if(m[i])std::cout<<i<<' '<<g.cells[i].w<<' '<<g.cells[i].n<<'\n';
}
