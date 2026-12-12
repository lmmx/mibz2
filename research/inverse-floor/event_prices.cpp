#include "event_cost.hpp"
#include <chrono>
#include <fstream>
using namespace eventcost;
using namespace std;
static uint64_t checked=0,answers=0,solutions=0;
static u read32(istream&in){u x;in.read((char*)&x,4);assert(in);return x;}
struct At{
    Position pos;
    u at=none,ord=0;
    explicit At(const Builder&b,u i):pos{i,0}{
        for(u j=0;j<b.k;j++)pos=b.move_mark(j,pos);
        for(u j=0;j<b.g.node.size();j++){
            auto&v=b.g.node[j];
            if(v.lo<=pos.row&&pos.row<v.hi){at=j;ord=pos.row-v.lo;break;}
        }
    }
};
using Clock=chrono::steady_clock;
void audit(const Builder&b,u block,u mark,const Bytes&ans,const Truth*truth){
    Prediction z(b);
    At pos(b,mark);u leaf=none;
    auto a=z.scan(!block,pos.at,pos.ord,&leaf);
    Spelling s(z,a.next);
    reset::Route r(b,false);Options t(b,r);
    if(t.missing){assert(!block);return;}
    ll tied_cost=Flow::inf;
    for(bool tied:{true,false}){
        auto time=Clock::now();
        Model m(z,s,t,tied);
        auto setup=chrono::duration_cast<chrono::nanoseconds>(Clock::now()-time).count();
        for(u rule=tied?2:0;rule<4;rule++){
            if(!tied&&rule==2)continue;
            if(tied&&rule==3)break;
            if(rule==1&&!m.hash){assert(!block);continue;}
            ll val=0;u edges=0;
            time=Clock::now();
            auto w=rule<2?m.local(rule==1):m.solve(val,edges);
            auto ns=chrono::duration_cast<chrono::nanoseconds>(Clock::now()-time).count();
            Result out(m,w);auto q=out.z;
            assert(q.expanded==m.price(w));
            if(rule>=2){
                assert(q.expanded==val);
                if(!block){assert(val==m.brute(checked));solutions++;}
                if(tied)tied_cost=val;
                else assert(val<=tied_cost);
            }
            if(!block){
                for(u i=0;i<b.n;i++){
                    At p(b,i);
                    u h=p.at==none?none:a.probe[b.g.node[p.at].base+p.ord];
                    out.audit(p.pos,p.at,h,truth->answer(i));answers++;
                }
            }else{
                q.seam=out.audit(pos.pos,pos.at,leaf,ans);
                cout<<block<<'\t'<<b.k<<'\t'<<rule<<'\t'<<b.n<<'\t'<<z.events<<'\t'<<z.bands.size()<<'\t'<<s.frozen<<'\t'<<m.vars<<'\t'<<m.allpairs<<'\t'<<m.active_pairs<<'\t'<<m.ids<<'\t'<<edges<<'\t'<<q.raw<<'\t'<<q.expanded<<'\t'<<q.mass<<'\t'<<q.weighted<<'\t'<<q.uses<<'\t'<<q.live<<'\t'<<q.chunk_raw<<'\t'<<q.chunk<<'\t'<<q.largest<<'\t'<<q.shift<<'\t'<<q.seam<<'\t'<<setup<<'\t'<<ns<<'\n';
            }
        }
    }
}
void tiny(){
    for(u n=1;n<=10;n++)for(u x=0;x<(1u<<n);x++){
        V<u>input;
        for(u i=0;i<n;i++){
            byte_t a=(x>>i)&1;
            if(input.size()&&byte_t(input.back())==a)input.back()+=256;
            else input.push_back(256+a);
        }
        Builder b(input);Truth t(input,false);
        for(u k:{4,6,10}){
            while(b.k<k)b.advance();
            audit(b,0,0,{},&t);
        }
    }
}
int main(int argc,char**argv){
    tiny();
    cerr<<checked<<" brute prices, "<<solutions<<" closure optima, "<<answers<<" valid-domain marked tests\n";
    if(argc==1)return 0;
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);
    assert(in&&ref);
    u block=0;
    cout<<"block\tk\trule\tn\th\tpackets\tfrozen\tvars\tpairs\tactive\tvertices\tedges\traw\tdecoded\tweight\tpayload\tuses\tlive\tchunk_raw\tchunks\tmax\tchange\tseam\tsetup_ns\tchoose_ns\n";
    while(in.peek()!=EOF){
        ++block;u r=read32(in);V<u>input(r);
        in.read((char*)input.data(),4*r);assert(in);
        Builder b(input);
        u mark=read32(ref);Bytes out(b.n);
        ref.read((char*)out.data(),b.n);assert(ref);
        for(u k:{18,24,32}){
            while(b.k<k)b.advance();
            audit(b,block,mark,out,nullptr);
        }
        if(argc==4&&block==u(atoi(argv[3])))break;
    }
    if(argc==3)assert(block==431&&ref.peek()==EOF);
    cerr<<block<<" corpus blocks checked\n";
}
