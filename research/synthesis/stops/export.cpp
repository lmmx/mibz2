#include "../diagonal/test.hpp"
int main(int argc,char**argv){
    assert(argc==4);
    std::ofstream runs(argv[2],std::ios::binary),raw(argv[3],std::ios::binary);
    auto word=[](std::ostream&f,uint32_t x){for(int q=0;q<4;++q)f.put(char(x>>(8*q)));};
    for(int i=0;i<431;++i){
        auto c=diag::read(diag::stem(argv[1],i));
        word(runs,c.runs.size());
        for(auto t:c.runs)word(runs,uint32_t(t.len)<<8|t.symbol);
        word(raw,c.primary);
        diag::Dense d(c);
        int x=c.primary;
        for(int j=0;j<c.n;++j){raw.put(char(d.f[x]));x=d.psi[x];}
    }
    assert(runs&&raw);
}
