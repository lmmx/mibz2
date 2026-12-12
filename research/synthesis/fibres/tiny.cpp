#include "undo.hpp"
#include <map>
#include <set>
#include <random>
using namespace fibre;
using std::map;
using std::set;
using Supports=vector<set<std::tuple<int,int,int>>>;
struct Group {uint64_t count=0;Action a;Supports hit;};
int main(){
    std::mt19937 g(321039);
    long long tests=0,words=0,total=0;
    uint64_t max=0;Cost q;
    for(int z=0;z<425;z++){
        int n=z<42?z%7:1+g()%7,k=z<42?2+z/14:2+g()%5;
        int lens[W][256]={},r[W]={}; Record b;
        vector<vector<int>> ranks(n);
        for(int j=0;j<n;j++){
            for(int h=1;h<k;h++)
                lens[j][h]=z<42||z%3==0?1:g()%3;
            int x=lens[j][1+g()%(k-1)];
            b.push(Slot(z<42?1+z/7%2:1+g()%4,lens[j],x,k));
            for(int h=1;h<k;h++)if(lens[j][h]==x)ranks[j].push_back(h);
        }
        map<vector<int>,Group> a;
        auto all=[&](auto rec,int i)->void {
            if(i<n){
                for(int j:ranks[i]){r[i]=j;rec(rec,i+1);}return;
            }
            // Independent forward movement over k named positions.
            vector<int> s(k),h(k);std::iota(s.begin(),s.end(),0);
            vector<int> key;vector<Label> moves;
            for(int j=0;j<n;j++){
                int x=s[r[j]];s.erase(s.begin()+r[j]);s.insert(s.begin(),x);
                moves.push_back({x,h[x],r[j]});h[x]+=b.slots[j].width;
            }
            key=s;key.insert(key.end(),h.begin(),h.end());
            auto& cell=a[key];++cell.count;cell.a=b.evaluate(r);
            assert(std::equal(h.begin(),h.end(),cell.a.H.begin()));
            assert(std::equal(s.begin(),s.begin()+cell.a.d,cell.a.order.begin()));
            cell.hit.resize(n);
            for(int j=0;j<n;j++)cell.hit[j].emplace(moves[j].a,moves[j].h,moves[j].r);
            words++;
        };
        all(all,0);
        for(auto& pair:a){
            auto& c=pair.second;Supports got(n);
            auto x=b.reverse(c.a,q,[&](int i,Label o){got[i].emplace(o.a,o.h,o.r);});
            assert(c.hit==got&&x==c.count);
            tests++;max=std::max(max,x);total+=x>1;
        }
    }
    // First-use ranks beyond the 32-bit repeat mask.
    for(int i=0;i<80;i++){
        Record b;int rank[W]={};
        for(int j=0;j<W;j++){rank[j]=200+g()%24;b.push(Slot(1,nullptr,0,256));}
        auto a=b.evaluate(rank);
        auto x=b.reverse(a,q,[&](int j,Label o){assert(rank[j]==o.r);});
        assert(x==1);
    }
    std::cout<<"alternative words "<<words<<" groups "<<tests<<" ambiguous "<<total<<" maximum "<<max<<" states "<<q.nodes<<" plus 80 fresh words\n";
}
