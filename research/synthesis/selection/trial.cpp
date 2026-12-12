#include "mesh.hpp"
#include <chrono>
using namespace selectq;
using std::cout;
using std::string;
using Clock=std::chrono::steady_clock;
struct Envelope {
    vector<Price> score;
    int bh=0;
    Price best=INF;
    Envelope(const Mesh& m, Fees f){
        int limit=1;for(auto& a:m.v)limit=std::max(limit,a.w);
        score.resize(limit+1);score[1]=m.n*f.step;
        auto add=[&](int l,int r,Price x){if(l<r){score[l]+=x;score[r]-=x;}};
        for(auto& a:m.v) {
            add(1,a.w,a.d*(f.join-a.w*f.step));
            int low=a.w,prev=a.w;
            for(int j:a.from){
                int w=j>=0?m.v[j].w:1;
                add(w,prev,f.gap);low=std::min(low,w);prev=w;
            }
            if(a.span>1)add(low,a.w,f.word*a.span+f.desc);
        }
        for(int h=1;h<=limit;h++) {
            score[h]+=score[h-1];
            if(score[h]<best){best=score[h];bh=h;}
        }
        assert(best==m.measure(m.threshold(bh)).score(f));
    }
};
struct Total {
    vector<Price> diff=vector<Price>(900005);
    Price price=0,scalar=0;int n=0;
    void update(const Envelope& e,Price p) {
        assert(p<=e.best);
        for(int j=1;j<int(e.score.size());j++)diff[j]+=e.score[j]-e.score[j-1];
        price+=p;scalar+=e.best;++n;
    }
    void print(Fees f){
        Price running=0,least=INF,at=0;
        for(int j=1;j<int(diff.size());j++){
            running+=diff[j];
            if(running<least)least=running,at=j;
        }
        std::cerr<<n<<" join "<<f.join<<" gap "<<f.gap<<" common "<<at<<" "<<least<<" byblock "<<scalar<<" cut "<<price<<"\n";
    }
};
int main(int argc,char**argv){
    if(argc<2)return 1;
    Fees bids[]={{4,0,0},{4,8,0},{4,32,0},{4,128,0},{4,8,8}};
    std::array<Total,5> tot;
    cout<<"block,join,gap,base,price,threshold,k,visits,joins,labels,visible,frags,selected,flat,packed,arrivals,departures,raw,bytes\n";
    double acq=0,sol=0,post=0;
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++) {
        auto path=stem(argv[1],i);
        auto ref=diag::file(path+".block");
        auto col=diag::read(path);
        auto t=Clock::now();
        Order d;d.load(col);Builder u(d);u.build(false,1);
        Mesh m(u);
        auto elapsed=[](Clock::time_point t){return std::chrono::duration<double,std::milli>(Clock::now()-t).count();};
        acq+=elapsed(t);
        for(int j=0;j<5;j++){
            Fees f=bids[j];
            auto e=Envelope(m,f);
            t=Clock::now();
            auto [s,x]=m.optimum(f);
            sol+=elapsed(t);
            tot[j].update(e,s.score(f));
            t=Clock::now();
            Residual r(u,1);m.use(x,r);
            Program p;p.build(r,false,true);
            assert(p.used==U(s.memory)&&p.book.size()==U(s.labels+256));
            rest::Reader z;
            z.checked(p,col.crc,ref);z.links(r);
            assert(z.packed);
            cout<<i<<","<<f.join<<","<<f.gap<<","<<4*col.n<<","<<s.score(f)<<","<<e.best<<","<<e.bh<<","<<s.n<<","<<s.build<<","<<s.labels<<","<<s.memory<<","<<s.fragments<<","<<s.active<<","<<s.flat<<","<<z.packed<<","<<p.sources<<","<<p.departures.size()<<","<<col.n<<","<<ref.size()-4<<"\n";
            post+=elapsed(t);
        }
    }
    for(int j=0;j<5;j++)tot[j].print(bids[j]);
    std::cerr<<"from runs ms "<<acq<<" solvers "<<sol<<" verify "<<post<<"\n";
}
