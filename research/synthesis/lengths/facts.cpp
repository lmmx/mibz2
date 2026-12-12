#include "source.hpp"
using namespace codeword;
using std::cout;
using M=std::map<vector<int>,long>;
M shapes[4];
std::map<int,long> gap[4],savings[4],lengths,digits,deep,by_rank;
long symbols,bits,groups,trees,coalesced,maxcost[4],frequencies[4][21],priced[4][21],totals[4];
void block(const Block& b) {
    symbols+=b.code.size();bits+=b.pos.back()-b.pos.front();groups+=b.which.size();
    std::set<int> active(b.which.begin(),b.which.end());
    trees+=active.size();
    vector<std::array<vector<int>,4>> saved(b.trees.size());
    for(int id:active) {
        const Tree& t=b.trees[id];
        assert(t.h.first[20]+t.h.count[20]==(1<<20));
        auto& d=saved[id];
        for(int k=0;k<4;++k) {
            int cap=std::array<int,4>{0,1,2,9}[k];
            auto kind=[&](int i){return t.lengths[i]*512+(i==t.end()?258:std::min(i,cap));};
            d[k]=t.decide(kind);
            vector<int> shape;
            for(int depth:{3,4,5,6,7,8,9,10,11,12,13,20}) {
                shape.clear();shape.push_back(depth);
                for(int i:t.h.syms)if(d[k][i]<=depth)shape.push_back((d[k][i]<<16)|kind(i));
                shapes[k][shape]++;
            }
        }
        for(int j=0;j<(int)b.code.size();++j)if(id==b.which[j/50]) {
            int i=b.code[j],l=t.lengths[i];
            ++lengths[l];++by_rank[i];if(i<2)++digits[l];if(i>=10)++deep[l];
            for(int k=0;k<4;++k) {
                int g=d[k][i]; ++gap[k][g];++savings[k][l-g];
                totals[k]+=g;maxcost[k]=std::max(maxcost[k],long(g));
            }
        }
    }
    b.runs([&](const Tree&,int start,int end){
        ++coalesced;
        for(int k=0;k<4;++k) {
            const auto& d=saved[b.which[start/50]][k];
            for(int width:{6,8,9,10,11,12,14,16}) {
                for(int j=start;j<end;) {
                    int p=b.pos[j],v=j;
                    while(j<end&&b.pos[j]+d[b.code[j]]-p<=width)++j;
                    ++frequencies[k][width];
                    if(v==j){++j;++priced[k][width];}
                }
            }
        }
    });
}
int main(int argc,char**argv) {
    assert(argc==2);
    for(int i=0;i<431;++i)block(Block(argv[1],i));
    cout<<"symbols "<<symbols<<" bits "<<bits<<" active "<<trees<<" groups "<<groups<<" runs "<<coalesced<<"\n";
    cout<<"l n digits >=10 rank(l)\n";for(auto [i,n]:lengths)cout<<i<<" "<<n<<" "<<digits[i]<<" "<<deep[i]<<" "<<by_rank[i]<<"\n";
    cout<<"A "<<by_rank[0]<<" B "<<by_rank[1]<<"\n";
    for(int k=0;k<4;++k) {
        cout<<"kind "<<k<<" first "<<totals[k]<<" mean "<<double(totals[k])/symbols<<" max "<<maxcost[k]<<" saved";
        for(auto [r,n]:savings[k])cout<<" "<<r<<"="<<n;
        cout<<"\nshapes";
        for(int depth:{3,4,5,6,7,8,9,10,11,12,13,20}) {
            long n=0;for(auto& [a,y]:shapes[k])if(a[0]==depth)++n;
            cout<<" "<<depth<<"="<<n;
        }
        cout<<"\nwidth steps overflow symbols/step\n";
        for(int w=1;w<=20;++w)if(frequencies[k][w])
            cout<<w<<" "<<frequencies[k][w]<<" "<<priced[k][w]<<" "<<double(symbols)/frequencies[k][w]<<"\n";
    }
}
