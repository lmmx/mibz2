#include "route.hpp"
#include "pivot.hpp"
#include "../obstruction/chain.hpp"
using namespace directions;
bool pivot=false;
int total=0,ok=0,checks=0,opt=0,passes=0,geometry=0,maxpass=0;
long long sum=0;
void test(const Column& c,int how,int id=-1,const Bytes& gold={}){
    Net g;g.load(c);Words w;int mark=g.e[g.mark].at[OUT];
    ++total;
    if(id<0&&Table(g).period()!=c.n)return;
    ++ok;int t=0,nodes=0;
    bool check=id<0||id==2||id==210;
    while(g.n>1){
        Forecast f(g,mark);
        int flips=0,tried=0,improved=0,rounds=0;
        if(pivot){
            f.suffix(false);
            Pivot q(f,how==4?1:how==5?16:0);
            q.run(how==0?1:how==1?2:how==3?4:256);
            flips=q.flips;tried=q.tried;improved=q.improved;rounds=q.rounds;
            if(check&&how==2&&g.size()<=13){assert(q.stable());++opt;}
        }else if(how==2)f.best();
        else f.suffix(how==0);
        f.check(how);
        auto s=f.b;
        if(!pivot&&how==2&&check&&g.size()<=13){
            assert(s.peak==f.brute());++opt;
        }
        Stage z(f,w);
        bool yes=z.build(check);assert(yes);
        auto b=z.b;
        if(check){z.audit();++checks;sum+=g.n-g.order();}
        nodes+=g.order();
        if(id!=-1)std::cout<<id<<','<<how<<','<<t<<','<<c.n<<','<<g.n<<','<<g.order()<<','<<g.size()<<','
          <<b.count<<','<<b.mass<<','<<b.peak<<','<<b.meets<<','<<b.queries<<','<<b.vars<<','<<b.clauses<<','<<b.edges<<','<<b.cycles<<','<<b.rot<<','<<b.first<<','<<b.second<<','<<b.extra<<','<<z.next.order()<<','<<z.next.size()<<','<<nodes<<','<<w.levels.size()<<','<<w.names.size()-257;
        if(id!=-1){
            if(pivot)std::cout<<','<<flips<<','<<tried<<','<<improved<<','<<rounds;
            std::cout<<'\n';
        }
        ++passes;++t;
        g=std::move(z.next);mark=z.start;
    }
    maxpass=std::max(maxpass,t);
    auto x=final_word(g,w,c.n);assert(int(x.size())==c.n);
    std::rotate(x.begin(),x.begin()+1,x.end());
    auto y=parse(x);
    if(id>=0){
        assert(y&&y->size()+4==gold.size()&&std::equal(y->begin(),y->end(),gold.begin()+4)&&crc(*y)==c.crc);
    }else{
        Dense d(c);int j=c.primary;
        for(int i=0;i<c.n;i++){assert(x[i]==d.f[j]);j=d.psi[j];}
        assert(y==d.scalar(c.primary));
    }
}
void header(){
    std::cout<<"block,policy,depth,n,active,v,e,births,mass,peak,meets,tests,vars,implications,split,cycles,rot,legs,labels,powers,nextv,nexte,nodes,levels,entries";
    if(pivot)std::cout<<",flips,tried,improved,rounds";
    std::cout<<'\n';
}
int main(int argc,char**argv){
    if(argc>1&&std::string(argv[1])=="pivot"){pivot=true;--argc;++argv;}
    if(argc==1){
        synthetic([](const Column& c){for(int i=0;i<3;i++)test(c,i);});
        std::mt19937 gen(994);
        for(int i=0;i<3000;i++){
            Bytes b;
            for(int n=1+gen()%40;n;n--)b.insert(b.end(),1+gen()%10,Byte(gen()%5));
            auto c=encode(b);
            test(c,gen()%3);
        }
    }else if(std::string(argv[1])=="forced"){
        header();
        for(auto [a,k,m]:vector<std::tuple<int,int,int>>{{5,5,5},{5,65,65},{5,1025,1025},{73,730,1230}}){
            forced::Chain s(a,k,m);for(int h=0;h<3;h++)test(from(s.l,0),h,-k);
        }
        for(int n:{15,101,127,900000}){
            Bytes l(n);l[0]=1;for(int h=0;h<3;h++)test(from(l,0),h,-n);
        }
    }else{
        header();
        for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
            auto s=stem(argv[1],i);auto c=read(s);auto gold=file(s+".block");
            if(pivot){for(int h:{0,1,2,4,5})test(c,h,i,gold);}
            else for(int h=0;h<3;h++)test(c,h,i,gold);
        }
    }
    std::cerr<<total<<" tests "<<ok<<" full "<<passes<<" passes "<<checks<<" checked "<<sum<<" gaps "<<opt<<" exhaustive optima "<<maxpass<<" max depth\n";
}
