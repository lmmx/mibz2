// Validate the compact witness lists. No CRC search is needed.
#include "reordering.hpp"
#include <sstream>
#include <map>
using namespace std;using namespace payload;
int main(int argc,char**argv){
    assert(argc==4);
    ifstream file(argv[2]);string line;getline(file,line);assert(file&&line.starts_with("block\t"));
    map<u,V<u>> choose;
    while(getline(file,line)){
        auto end=line.find_last_of('\t');assert(end!=string::npos);
        u id=stoul(line);assert(!choose.contains(id));
        auto&v=choose[id];istringstream in(line.substr(end+1));
        while(getline(in,line,','))v.push_back(stoul(line));
    }
    Survey v;Audit a;Bytes out;Lap alt;u ok=0;
    Reordering check;cout<<"block\tchanged_rows\tpieces\tsame_address\trelocated_bytes\ttails\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&data){
        if(!i)out=data;
        if(!choose.contains(i)||choose[i].empty())return;
        v.find(z,l);V<Flip> phase;
        for(auto r:choose.at(i)){
            auto p=lower_bound(v.flips.begin(),v.flips.end(),r,[](const Flip&z,u x){return z.first<x;});
            assert(p!=v.flips.end()&&p->first==r&&p->fixed&&!p->delta);
            phase.push_back(*p);
        }
        a.apply(z,l,phase,data,out,alt);
        assert(!a.changed_len);
        check.check(z,l,phase,alt);
        cout<<i<<"\t"<<check.moved<<"\t"<<check.groups<<"\t"<<check.stays<<"\t"<<check.places<<"\t"<<check.lost<<"\n";++ok;
    });
    assert(ok==233&&choose.size()==233);
    ofstream f(argv[3],ios::binary);f.write((const char*)out.data(),out.size());assert(f);
    cerr<<"replayed "<<ok<<" full-block lists\n";
}
