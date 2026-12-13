#include "lanes.hpp"
#include <random>
using namespace prefix;
int main(){
    // Two necessary observations when the definition contains seeds only.
    {
        Lanes<4> a(256,0,'F');
        a.issue(a.close(256,0),136,247,9);
        auto x=a.close(136,1);
        assert(a.need(x,120)[0]==1&&!a.edge[1]);
        a.issue(x,0,120,16);
        assert(a.task.back().wait[0]==1);a.finish();a.validate(256);
    }
    {
        Lanes<4> a(256,0,'F');
        auto x=a.close(144,0);
        a.issue(a.close(256,0),111,247,9);
        assert(a.need(x,120)[0]==1&&!x.owe[0]);
        a.issue(x,0,120,24);
        assert(a.task.back().wait[0]==1);a.finish();a.validate(256);
    }
    std::mt19937 rng(2334431);
    long programs=0,assigned=0,reads=0;
    for(char mode:std::string("LFRP"))for(int j=0;j<2048;j++){
        int n=512+rng()%12000,cur=n;
        Lanes<4> a(n,rng()%64,mode);
        V pos{n},num{0};
        struct Named{int s,size;Lanes<4>::Name x;};
        vector<Named> seen;
        // A position has independent state here. Only the dependency
        // and sharing relation is being tested.
        while(cur){
            int w=std::min(cur,1+int(rng()%120));cur-=w;
            if(!seen.empty()&&rng()%5!=0){
                auto&b=seen[rng()%seen.size()];
                if(b.size<=w){a.issue(b.x,cur,b.s,b.size);reads+=b.size;assigned++;}
            }
            int r=pos.size(),q=std::max(0,r-1-int(rng()%4));
            seen.push_back({cur,pos[q]-cur,a.close(pos[q],num[q])});
            pos.push_back(cur);num.push_back(a.start());
        }
        a.finish();a.validate(n);programs++;
    }
    std::cout<<"necessary 2, random "<<programs<<", assigned "<<assigned<<", inputs "<<reads<<'\n';
}
