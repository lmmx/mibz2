#include "signature.hpp"
using namespace signature;
int main(int argc,char**argv){
    assert(argc==2);std::ifstream in(argv[1],std::ios::binary);
    Delivery d;Square s;
    std::cout<<"i\tgroups\tarcs\tunknown\tties\tsize\tsolutions\tsaved\tvalues\n";
    for(u i=0;i<431;i++){
        d.load(in,i);s.init(d,2);
        wide yes=0,first=s.size,values=1;
        for(auto h:s.open){
            auto&v=s.fields[h];
            auto n=1+((v.limit-1-v.key)>>v.bits);
            if(values>~wide(0)/n)values=~wide(0);else values*=n;
            std::cerr<<"block "<<i<<" field "<<h<<" key "<<v.key<<" variants "<<v.limit<<" bits "<<v.bits<<" choices "<<n<<'\n';
        }
        for(auto&e:s.unknown)std::cerr<<"  "<<e.a<<" ("<<s.groups[e.a].width<<") -> "<<e.b<<" ("<<s.groups[e.b].width<<") "<<e.target.size()<<'\n';
        if(s.size<=2000000)for(wide j=0;j<s.size;j++){
            if(s.trial(j)){yes++;first=std::min(j,first);}
        }
        std::cout<<i<<'\t'<<s.groups.size()<<'\t'<<s.tie.size()<<'\t'<<s.deferred.size()<<'\t'
                 <<s.unknown.size()<<'\t'<<s.size<<'\t'<<yes<<'\t'<<first<<'\t'<<values<<'\n';
    }
    assert(in.peek()==EOF);
}
