#include "square.hpp"
#include <set>
using namespace squares;
using namespace std;
L families=0,total=0,primitive=0,distinctMaps=0,gains=0,latched=0;
void run(const Public&g){
    int n=g.size(),k=g.count();++families;
    Graph graph(g);Delta f(graph);set<V> values;V p=g.base;
    V d=degree(g,p);Class all(graph,p,d,false),single(graph,p,d,true);
    UF x(n),y(n);gains+=single.split;latched+=single.pairs;
    for(int j=0;j<1<<k;++j){
        ++total;Bytes flags(k);
        for(int i=0;i<k;i++)flags[i]=(j>>i)&1;
        auto q=g.circuit(flags);
        int id=0,sz=0;do{++sz;id=q[id];}while(id);
        bool lap=sz==n;primitive+=lap;
        V z(n);int count=0;
        for(int i=0;i<n;++i){
            int h=p[i],a=p[h],b=q[q[i]];
            z[h]=f.at(h,flags,count);assert(p[z[h]]==b);
            x.merge(a,b);if(lap)y.merge(a,b);
        }
        values.insert(z);
        auto back=f.recover(z);
        for(int i=0;i<n;++i)assert(f.at(i,back,count)==z[i]);
        if(!f.cycles)assert(flags==back);
    }
    assert(values.size()==1u<<(k-f.cycles));distinctMaps+=values.size();
    for(int j=0;j<n;j++)for(int i=0;i<n;i++){
        assert((x.root(i)==x.root(j))==(all.a.root(i)==all.a.root(j)));
        assert((y.root(i)==y.root(j))==(single.a.root(i)==single.a.root(j)));
    }
}
void enumerate(Public&g,V&used,int i){
    if(i==g.size()){run(g);return;}
    enumerate(g,used,i+1);
    if(used[i])return;
    for(int j=i+1;j<g.size();++j)if(!used[j]){
        used[j]=1;g.sw.push_back({i,j});
        enumerate(g,used,i+1);
        used[j]=0;g.sw.pop_back();
    }
}
int main(){
    for(int n=1;n<=10;++n){
        Public g;
        for(int i=0;i<n;++i){g.base.push_back((i+1)%n);g.incoming.push_back(i*1301);}
        V used(n);enumerate(g,used,0);
    }
    cout<<"families "<<families<<" assignments "<<total<<" primitive "<<primitive<<" squares "<<distinctMaps<<" splits "<<gains<<" isolated "<<latched<<"\n";
}
