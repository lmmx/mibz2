#include "place.hpp"
#include "../obstruction/chain.hpp"
using namespace address;
using namespace diag;
long long cases=0,good=0,rows=0,used=0,cycles=0,edits=0,rings=0,drops=0,splits=0;
void check(const Column& c,int t,bool known=false,int block=-1,const Bytes* expected=nullptr){
    ++cases;
    Input z(c,t);
    z.solve();Writer<true> g(z);bool ok=g.run();
    if(!known){
        Dense d(c);
        auto v=d.scalar(c.primary);
        assert(ok==(d.period==c.n&&v));
        if(ok)assert(*v==g.out);
    }else assert(ok);
    if(expected){
        assert(*expected==g.out&&crc(g.out)==c.crc);
    }
    if(!ok)return;
    ++good;rows+=c.n;used+=g.out.size();cycles+=g.b.cycles;edits+=z.edit.size();
    rings+=g.b.ring;drops+=g.b.zero;splits+=g.b.split;
    auto& h=g.b;
    if(known){
        cout<<block<<','<<c.n<<','<<t<<','<<g.out.size()<<','<<z.edit.size()<<','<<z.book.a.size()<<','<<z.book.r.size()-z.first()<<','<<z.reports.size()<<','<<h.visits<<','<<h.needed<<','<<h.pieces<<','<<h.requested<<','<<h.seen<<','<<h.volume<<','<<h.singles<<','<<h.filled<<','<<h.zero<<','<<h.cycles<<','<<h.ring<<','<<h.split<<','<<h.longest;
        for(int i=0;i<3;i++)cout<<','<<h.counts[i]<<','<<h.bytes[i]<<','<<h.n16[i]<<','<<h.n64[i];
        cout<<'\n';
    }
}
int main(int argc,char** argv){
    cout<<"block,n,t,bytes,edit,states,rules,report,visits,needed,pieces,requested,states_sent,bytes_req,literals,bytes_lit,empty,cycles,lap,split,longest";
    for(auto i:{"rule","path","ring"})cout<<','<<i<<','<<i<<"_bytes,"<<i<<"_short,"<<i<<"_long";
    cout<<"\n";
    if(argc==1){
        synthetic([](const Column& c){for(int t:{0,1,2,4})check(c,t);});
        auto a=forced::Chain(73,730,1230);auto c=from(a.l,0);
        Bytes l(899999,1);l[0]=2;l[1]=0; // handled by tiny checks if not a lap
        for(int t:{0,1,16}){
            auto y=*Dense(c).scalar(0);c.crc=crc(y);
            check(c,t,true,-1,&y);
            check(from(l,0),t);
        }
        cerr<<cases<<" systems, "<<good<<" accepted, "<<rows<<" raw, "<<used<<" written once, "<<cycles<<" cycles, "<<rings<<" seed powers, "<<splits<<" splits, "<<edits<<" edits, "<<drops<<" empty roots\n";
        return 0;
    }
    for(int i=0;i<(argc>2?stoi(argv[2]):431);i++){
        auto p=stem(argv[1],i);auto c=read(p);auto y=file(p+".block");y.erase(y.begin(),y.begin()+4);
        for(int t:{0,1,4,8,16,32,64})check(c,t,true,i,&y);
        cout.flush();
    }
}
