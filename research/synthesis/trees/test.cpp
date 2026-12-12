#include "verify.hpp"
#include "../obstruction/chain.hpp"
using namespace trees;
int trials=0,small=0,stage=0,legal=0,shorter=0;
void test(const Column& c,int price,int stages,int id=-1,const Bytes& ref={}){
    Order a;a.load(c);Grammar book;
    ++trials;
    for(int k=0;k<stages&&a.n>1;k++){
        Product t(a,price,book);t.build();++stage;auto b=t.h.b;
        if(id==-1){
            verify(t);
            if(t.h.sorted.size()<=11){
                assert(t.h.best(0,Union(t.h.r))==b.score);++small;
            }
        }
        assert(b.area==c.n);
        if(id!=-1){
            std::cout<<id<<','<<price<<','<<k<<','<<c.n<<','<<a.n<<','<<t.h.r<<','<<b.edges<<','<<b.loops<<','<<b.eligible<<','<<b.chosen<<','<<b.visits<<','<<b.cycles<<','<<b.dropped<<','<<b.roots<<','<<b.peak<<','<<b.height<<','<<b.equal<<','<<b.one<<','<<b.both<<','<<b.junction<<','<<b.groups[0]<<','<<b.groups[1]<<','<<b.cap<<','<<b.parts<<','<<b.ties<<','<<b.aliases<<','<<b.items<<','<<b.vol<<','<<b.maxlen<<','<<t.out.n<<','<<book.nodes.size()<<','<<book.terms.size()-257<<'\n';
        }
        if(!b.chosen)break;
        a=std::move(t.out);
    }
    auto x=deliver(a,book,c.n);
    if(id>=0){
        assert(x&&x->size()+4==ref.size()&&std::equal(x->begin(),x->end(),ref.begin()+4)&&crc(*x)==c.crc);
        return;
    }
    Dense d(c);
    if(d.period<c.n){++shorter;assert(!x);}
    else {assert(x==d.scalar(c.primary));legal+=bool(x);}
}
void heading(){
    std::cout<<"block,price,depth,n,active,r,edges,loops,offered,chosen,parents,rejected,dropped,components,maxdegree,height,equal,one,both,adjacent,entries,exits,cap,parts,ties,aliases,items,volume,longest,remaining,nodes,terms\n";
}
int main(int argc,char**argv){
    if(argc>1&&std::string(argv[1])=="chain"){
        heading();
        for(auto [a,k,m]:vector<std::tuple<int,int,int>>{{5,5,5},{5,65,65},{5,1025,1025},{73,730,1230}}){
            forced::Chain s(a,k,m);
            for(int price:{-1,0,1,8})test(from(s.l,0),price,4,-k);
        }
        return 0;
    }
    synthetic([](const Column& c){for(int price:{-1,0,2,17})test(c,price,12);});
    std::mt19937 gen(6255);
    for(int i=0;i<4000;i++){
        Bytes b;
        for(int n=1+gen()%60;n;n--)b.insert(b.end(),1+gen()%12,Byte(gen()%8));
        auto c=i%2?encode(b):from(b,gen()%b.size());
        test(c,int(gen()%5)-1,12);
    }
    std::cerr<<trials<<" synthetic "<<stage<<" stages "<<small<<" brute optima "<<shorter<<" short "<<legal<<" legal\n";
    if(argc>1){
        heading();
        for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
            auto s=stem(argv[1],i);auto c=read(s);auto u=file(s+".block");
            for(int cost:{-1,0,1,16})test(c,cost,argc>3?std::atoi(argv[3]):6,i,u);
        }
    }
}
