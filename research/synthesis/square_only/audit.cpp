#include "square.hpp"
using namespace squares;
using namespace std;
struct Dual{
    V label,square;int a,b;
    Dual(const Public&g,const Bytes&f){
        int n=g.size();label.resize(n);square.resize(n);
        const auto&j=g.base;
        for(int i=0;i<n;++i){label[j[i]]=g.incoming[i];square[i]=j[j[i]];}
        int p=g.start;
        for(int i=0;i<g.count();++i){
            auto e=g.sw[i];if(f[i]){
                swap(square[e.x],square[e.y]);
                if(e.x==g.start||e.y==g.start)p=e.other(p);
            }
        }
        for(int i=0;i<g.count();++i){
            auto e=g.sw[i];if(f[i])swap(square[j[e.x]],square[j[e.y]]);
        }
        a=j[j[p]];b=square[j[g.start]];
    }
    V emit(int n)const{
        V w;int x=a,y=b;
        for(int j=0;j<n/2;++j){
            w.push_back(label[x]);w.push_back(label[y]);x=square[x];y=square[y];
        }
        if(n%2)w.push_back(label[x]);
        return w;
    }
};
void evaluate(int id,const Column&c,const Data&d,int kind){
    Model m(c,d,Split{kind},2);
    auto g=prepare(m,d.mark);auto f=answers(m,d,g);
    V p;Bytes ref;assert(g.splice(ref,p));
    auto dgr=degree(g,p);auto act=mobile(g,p);
    for(int j=0;j<g.count();j++)assert(bool(act[j])==(dgr[j]!=0));
    auto truth=g.circuit(f);Graph u(g);
    Class al(u,p,dgr,false),cl(u,p,dgr,true);Delta delta(u);
    V z(g.size());L reads[3]{};
    for(int i=0;i<g.size();i++){
        int count=0,x=g.base[i];
        z[x]=delta.at(x,f,count);++reads[count];
        assert(g.base[z[x]]==truth[truth[i]]);
    }
    assert(!delta.cycles&&delta.recover(z)==f);
    Dual v(g,f);auto words=v.emit(g.size());
    int q=d.mark;
    for(int j=0;j<g.size();++j){
        assert(v.square[g.base[j]]==g.base[truth[truth[j]]]);
        q=truth[q];assert(g.incoming[q]==words[j]);
    }
    assert(q==d.mark);
    cout<<id<<','<<kind<<','<<d.m<<','<<g.count()<<','<<sum(act)<<','<<delta.arcs<<','<<delta.maxlen
        <<','<<delta.cycles<<','<<al.split<<','<<cl.split<<','<<cl.lost<<','<<cl.pairs
        <<','<<reads[0]<<','<<reads[1]<<','<<reads[2]<<'\n';
}
int main(int argc,char**argv){
    assert(argc>=3);
    cout<<"block,kind,m,k,live,parity,longest,free,all,split,positions,locks,none,one,two\n";
    for(int i=0;i<(argc>3?atoi(argv[3]):431);i++){
        auto ck=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(ck)+".bands"))continue;
        auto d=Data::load(argv[2],ck);auto c=read(stem(argv[1],i));
        for(int j=0;j<4;j++)evaluate(i,c,d,j);
    }
}
