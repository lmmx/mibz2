#include "shelf.hpp"
#include <omp.h>
#include <sstream>
using namespace shelves;
struct Job{
    Phase p;Bytes mask;
    std::string run(u i){
        Layout t;std::ostringstream out;
        for(u r=0;r<3;r++){
            t.select(p,mask,r);
            for(u form=0;form<4;form++){
                if(form>=2)t.order(form==3);
                for(u width=(form<2?1:2);width<=(form==0?1:form==1?2:16);width*=2){
                    auto v=t.play(form,width);
                    out<<i;
                    for(u x:{r,form,width,t.n,t.k,v.slots,v.active,v.headers,v.classes,v.stores,v.changes,v.one,v.m1,v.m2,v.work})out<<'\t'<<x;
                    out<<'\n';
                }
            }
        }
        return out.str();
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    std::ifstream a(argv[1],std::ios::binary),b(argv[2],std::ios::binary);
    std::cout<<"i\trule\tform\twidth\tn\tk\tslots\tactive\theaders\tclasses\tstores\tchanges\tone\tm1\tm2\twork\n";
    for(u first=0;first<431;first+=12){
        auto c=std::min(12u,431-first);V<Job> rows(c);V<std::string> out(c);
        for(auto&x:rows){
            x.p.load(a);u n;b.read((char*)&n,4);assert(b&&x.p.raw.size()==n);
            x.mask.resize((n+7)/8);b.read((char*)x.mask.data(),x.mask.size());assert(b);
        }
        #pragma omp parallel for num_threads(3) schedule(dynamic)
        for(u j=0;j<c;j++)out[j]=rows[j].run(first+j);
        for(auto&s:out)std::cout<<s;
        std::cerr<<"through "<<first+c-1<<"\n";
    }
    assert(a.peek()==EOF&&b.peek()==EOF);
}
