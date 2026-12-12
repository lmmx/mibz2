#include "signature.hpp"
using namespace signature;
int main(int argc,char**argv){
    assert(argc==2);std::ifstream in(argv[1],std::ios::binary);
    Delivery d;Square s;
    for(u i=0;i<=376;i++)d.load(in,i);
    s.init(d,2);
    assert(s.open.size()==1&&s.deferred.size()==1&&s.unknown.size()==1);
    auto f=s.open[0],g=s.deferred[0];
    auto&t=s.groups[g];auto&v=s.fields[f];
    std::cout<<"line "<<v.line<<" slots "<<t.start<<".."<<t.start+t.width<<" bits "<<v.bits<<" limit "<<v.limit<<"\n";
    for(u h=t.start;h<t.start+t.width;h++)std::cout<<h<<" -> "<<s.to[h]<<"  ";
    std::cout<<"\n";
    for(wide key=v.key;key<v.limit;key+=1ULL<<v.bits){
        s.put(f,key);for(auto j:s.stack)s.assign(j,s.id);
        wide successes=0;
        std::cout<<"key "<<key<<" digit "<<t.digit<<" signature map";
        for(wide a=0;a<s.size;a++){
            auto ok=s.trial(a);successes+=ok;
            std::cout<<" "<<s.signature();
        }
        std::cout<<" solutions "<<successes<<"\n";
    }
}
