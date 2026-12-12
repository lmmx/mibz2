#include "marginal.hpp"
#include "test_tape.hpp"
#include <random>
using namespace marginal;
struct Audit {
    long long total=0,ok=0,full=0,edits=0,seams=0,compete=0,zero=0;
    bool test(const Tape& t,const Column& c,int block=-1,const Bytes& ref={}) {
        ++total;
        Dense d(c);
        auto z=d.scalar(c.primary);
        bool orbit=d.period==c.n,good=orbit&&z.has_value();
        full+=orbit;
        Sizes counts;
        Layout l(t,block<0?11:4096,counts,true);
        Spine s;
        if(!s.build(l.g)){assert(!orbit);return false;}
        Observer u(l,s);
        bool accepted=u.discover();
        if(orbit) {
            assert(accepted==good);
            // Independent reference. Establish the retained time of each
            // marker by literal walking for auditing only.
            vector<int> r(c.n,-1);int k=0;
            for(auto h:c.runs)for(int j=h.source;j<h.source+h.len;j++)
                if(h.len<=16||j==c.primary)r[j]=k++;
            assert(k==l.m);
            vector<int> row(l.m);
            for(int j=0;j<c.n;j++)if(r[j]>=0)row[r[j]]=j;
            auto cvt=[&](Pos p){
                int v=row[p.x];
                while(p.o--){v=d.psi[v];assert(r[v]<0);}
                return v;
            };
            auto p=project(c,diag::counts(c));
            assert(int(u.hits.size())==p.stats.hits);
            for(auto e:u.hits) {
                int v=cvt(e.p);bool f=false;
                for(int j=0;j<4;j++){assert(d.f[v]==e.a);v=d.psi[v];if(j<3&&v==c.primary)f=true;}
                assert(e.b==d.f[v]&&f==e.clip);
            }
            compete+=u.b.links;
            assert(u.b.clipped==p.stats.discarded&&u.b.links==p.stats.competing);
            assert(u.edits.size()==p.edits.size());
            vector<diag::Patch> a;
            for(auto e:u.edits){
                int v=cvt(e.p);for(int j=0;j<4;j++)v=d.psi[v];
                a.push_back({v,e.a,e.b});
            }
            std::sort(a.begin(),a.end(),[](auto x,auto y){return x.row<y.row;});
            for(int i=0;i<int(a.size());i++)
                assert(a[i].row==p.edits[i].row&&a[i].value==p.edits[i].value&&a[i].copies==p.edits[i].copies);
        }
        if(!accepted){assert(!good);return false;}
        Network net(l,std::move(s));
        Output out;
        bool done=out.emit(net,u.edits,u.length);
        assert(done==good);
        if(!done)return false;
        assert(out.data==*z);++ok;edits+=u.edits.size();seams+=out.cross;zero+=u.b.zeros;
        if(block>=0){
            assert(ref.size()==out.data.size()+4&&std::equal(out.data.begin(),out.data.end(),ref.begin()+4)&&crc(out.data)==t.crc);
            auto b=u.b;
            std::cout<<block<<','<<c.n<<','<<l.m<<','<<b.rules<<','<<b.bands<<','<<b.uniform<<','<<b.lookups<<','<<b.heads<<','<<b.masks<<','<<b.pools<<','<<b.searched<<','<<b.inner;
            for(auto w:b.cross)std::cout<<','<<w;
            std::cout<<','<<b.reverse<<','<<b.selectors<<','<<b.links<<','<<u.edits.size()<<','<<b.zeros<<','<<out.cross<<','<<out.probes<<','<<out.data.size()<<','<<c.crc<<'\n';
        }
        return true;
    }
};
int main(int argc,char** argv) {
    Audit a;
    diag::synthetic([&](const Column& c){a.test(make_tape(c),c);});
    std::mt19937 rng(78100);
    for(int i=0;i<2500;i++){
        Bytes x;
        int n=rng()%42;
        for(int j=0;j<n;j++)x.insert(x.end(),1+rng()%19,Byte((rng()%4)*85));
        x.push_back(19);auto c=encode(x);c.primary=rng()%c.n;
        a.test(make_tape(c),c);
    }
    std::cerr<<"tiny "<<a.total<<" full "<<a.full<<" accepted "<<a.ok<<" edits "<<a.edits<<" beyond "<<a.seams<<" conflicts "<<a.compete<<" zeros "<<a.zero<<"\n";
    if(argc==1)return 0;
    std::cout<<"block,n,m,rules,bands,uniform,rank,fragment_probes,mask_probes,pool_probes,qualified,inner,s1,s2,s3,s4,reverse,checked,conflicts,edits,zero,beyond,probes,decoded,crc\n";
    for(int i=0;i<(argc==2?431:std::atoi(argv[2]));i++) {
        auto b=stem(argv[1],i);
        assert(a.test(Tape::load(b),read(b),i,file(b+".block")));
    }
}
