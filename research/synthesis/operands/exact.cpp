#include "encoded.hpp"
using namespace receipt;
int main(int argc,char **argv){
    if(argc!=2)return 2;
    I steps=0,blocks=0,packets=0,tickets=0,words=0,keys=0,spare=0,escaped=0,tables=0,acts=0,sub=0;
    int max_base=0,max_round=0;
    visit(argv[1],cin,[&](const Header &h){
        auto m=make_unique<Machine[]>(6);
        for(int i=0;i<int(h.t.size());i++){
            auto &x=h.t[i];if(x.lut.empty())continue;
            int j=x.width;
            for(;j>=1;j--){
                Ceiling z(x,j);
                if(z.root<0||z.needed>16)continue;
                m[i].build(x,z);
                verify(z,m[i],steps);
                max_base=max(max_base,m[i].charges.base[8]);
                max_round=max(max_round,m[i].charges.rounded[8]);
                tables++;
                keys+=m[i].used;
                acts+=128*(z.compact[0]+z.compact[1]);
                spare+=256-m[i].charges.rounded[8];
                sub+=m[i].charges.base[8]>128;
                break;
            }
            assert(j>0);
        }
        Emit d; d.scan(h.data.v.data(),h.start,m.get(),coalesce(h));
        Y bytes(h.size()+64);
        int n=d.recover(m.get(),bytes.data());
        if(n!=h.size()||d.at!=h.end||d.words!=n){
            cerr<<"block "<<h.index<<" words "<<n<<" vs "<<h.size()<<" at "<<d.at<<" vs "<<h.end<<endl;
            abort();
        }
        for(int j=0;j<n;j++)if(bytes[j]!=h.symbol[j]){
            cerr<<"block "<<h.index<<" at "<<j<<" got "<<int(bytes[j])<<" want "<<h.symbol[j]<<endl;
            abort();
        }
        blocks++;packets+=d.data.size();tickets+=d.end.size();words+=d.words;escaped+=d.escaped;
    });
    cout<<"blocks "<<blocks<<" books "<<tables<<" tests "<<steps<<" symbols "<<words<<" packets "<<packets
        <<" ends "<<tickets<<" escaped "<<escaped<<" bytes "<<packets*sizeof(Packet)+tickets*sizeof(End)<<'\n';
    cout<<"control_pairs "<<acts<<" table_slots "<<keys<<" max_count_map "<<max_base<<" larger_than_128 "
        <<sub<<" max_rounded "<<max_round<<" remaining "<<spare<<'\n';
}
