#include "reconnect.hpp"
#include <chrono>
#include <sstream>
using namespace std;using namespace payload;
using Clock=chrono::steady_clock;
void auditline(ostream&out,u i,const Block&z,const Lap&l,const Meeting&m,const V<Flip>&a,const Audit&t,u limit,bool fixed){
    out<<i<<'\t'<<l.decoded.size()<<'\t'<<z.n<<'\t'<<z.beg<<'\t'<<z.end-z.beg<<'\t'<<z.symbol.size()
        <<'\t'<<limit<<'\t'<<fixed<<'\t'<<m.half[0].site.size()<<'\t'<<m.half[1].site.size()
        <<'\t'<<m.half[0].count<<'\t'<<m.half[1].count<<'\t'<<m.matches.size()
        <<'\t'<<a.size()<<'\t'<<t.letters<<'\t'<<t.codes<<'\t'<<t.changed_len<<'\t'<<t.chars
        <<'\t'<<t.differing<<'\t'<<t.words<<'\t'<<t.lines<<'\t'<<t.first<<'\t'<<t.last
        <<'\t'<<t.raw<<'\t'<<t.byte<<'\t'<<t.footprint<<'\t';
    for(u j=0;j<a.size();j++)out<<(j?",":"")<<a[j].first;
    out<<'\n';
}
int main(int argc,char**argv){
    assert(argc>=3);Bytes out;Survey v;Meeting m;Audit t;Lap other;
    u limit=argc>3?stoi(argv[3]):22,fixed=argc>4?stoi(argv[4]):1;
    u split=argc>5?stoi(argv[5]):1,lane=argc>6?stoi(argv[6]):0;
    auto start=Clock::now();
    cout<<"block\tbytes\tn\tbeg\tbits\tsymbols\tlimit\tfixed\tleft\tright\tpaths1\tpaths2\tmatches\tflips\tletters\tcodes\tresize\tgroups\tchanged_bits\tu64s\tlines\tfirstbit\tlastbit\tfirstraw\tfirstout\taltered\tselections\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&data){
        if(!i)out=data;
        if(argc>7){bool ok=false;for(int j=7;j<argc;j++)if(i==u(stoi(argv[j])))ok=true;if(!ok)return;}
        if(i%split!=lane||z.n<=450000)return;
        v.find(z,l);t=Audit{};V<Flip> a;
        if(m.choose(v,l,limit,fixed)){
            m.meet(l);
            if(!m.matches.empty()){
                a=m.prefer(z,l);
                t.apply(z,l,a,data,out,other);
                assert(!fixed||!t.changed_len);
            }
        }
        auditline(cout,i,z,l,m,a,t,limit,fixed);cout.flush();
        if(i%10==0||argc>7)cerr<<"block "<<i<<" matches "<<m.matches.size()<<" elapsed "
            <<chrono::duration<double>(Clock::now()-start).count()<<"\n";
    });
    ofstream file(argv[2],ios::binary);file.write((const char*)out.data(),out.size());assert(file);
}
