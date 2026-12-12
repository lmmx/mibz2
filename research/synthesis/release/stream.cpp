#include "active.hpp"
#include <random>
using namespace release;
// Test any single permutation with every spelling a single byte, by
// letting Q be identity and representing B as one band per visit.
// Each band needs its chronological terminal, all identical for Q=I.
// To exercise varied spellings make Q a genuine arbitrary stable filter.
Data generate(std::mt19937&g,int n,int side){
    Data d{};
    d.mark=g()%n;d.n=d.m=n;
    d.letters.resize(n);
    for(auto&c:d.letters)c=g()%side;
    std::array<int,256> f{};
    for(int c:d.letters)f[c]++;
    int k=0;for(auto&x:f){int y=x;x=k;k+=y;}
    vector<int> P(n),row(n),rev(n);
    std::iota(row.begin(),row.end(),0);
    std::shuffle(row.begin(),row.end(),g);
    for(int i=0;i<n;i++)rev[row[(i+1)%n]]=row[i];
    for(int j=0;j<n;j++)P[f[d.letters[j]]++]=j;
    for(int i=0;i<side;i++)d.dict.push_back(Bytes{Byte(i)});
    for(int i=0;i<n;i++)d.bands.push_back({i+1,rev[P[i]],d.letters[P[i]]});
    return d;
}
int main(int argc,char**argv){
    Interpreter a;
    if(argc<3){
        std::mt19937 g(171784);
        int tests=0;
        for(int i=0;i<3000;i++){
            auto d=generate(g,1+g()%500,1+g()%23);
            Source q(d);
            a.name(q);
            Forward ref;assert(ref.build(d,{8,4096},8,96,true));ref.verify(d,{8,4096},8);
            // Skip unfinished-token laps.
            int v=ref.start;Sink oracle;
            do{
                oracle.append(d.dict[ref.label[v/8]]);v=ref.step(v,ref.link[v]);
            }while(v!=ref.start);
            if(oracle.count==4)continue;
            Bytes compare=ref.spell(d,8);
            for(int mode:{0,1,8,32}){
                auto r=a.execute(q,mode);
                assert(r.initial==0&&r.sink.output==compare&&~r.sink.crc==crc(compare)&&r.all>=d.m-1&&r.all<=d.m);
                tests++;
            }
        }
        std::cout<<"synthetic full cycles "<<tests<<"\n";return 0;
    }
    std::cout<<"block,mode,first,initial,kb,block64,halfn,all,ranges,serial,decoded,crc\n";
    for(int j=0;j<(argc>3?atoi(argv[3]):431);j++){
        auto hash=key(argv[1],j);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(hash)+".bands"))continue;
        Data d=Data::load(argv[2],hash);Source q(d);
        a.name(q);
        Bytes gold=file(stem(argv[1],j)+".block");
        Order oracle;oracle.load(d);
        Curve ref(oracle);
        for(int mode:{0,1,8,32}){
            auto r=a.execute(q,mode);
            ref.ask(mode);
            auto&out=r.sink.output;
            assert(r.initial==0&&out.size()+4==gold.size()&&std::equal(out.begin(),out.end(),gold.begin()+4));
            assert(~r.sink.crc==hash&&r.all==ref.last()&&r.kb==ref.first(1024)&&r.block==ref.first(65536)&&r.half==ref.first(q.n/2));
            std::cout<<j<<","<<mode<<","<<r.first<<","<<r.initial<<","<<r.kb<<","<<r.block<<","<<r.half<<","<<r.all<<","<<r.ranges<<","<<r.serial<<","<<out.size()<<","<<hash<<"\n";
        }
    }
}
