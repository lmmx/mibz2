#include "../recency/local.hpp"
#include <map>
using namespace recency;
using i64=long long;
struct q {
    i64 all=0, valid=0, distinct=0, live=0, maxlive=0, wide=0, mask=0, overlapping=0;
    std::vector<i64> fingers=std::vector<i64>(200000);
};
int main(int argc,char**argv){
    if(argc<2)return 2;
    std::map<std::pair<int,int>,q> report;
    int blocks=0;
    for(int j=0;j<431;j++){
        auto a=Raw(Tape::load(stem(argv[1],j)));
        if(a.n<65536)continue;
        ++blocks;
        for(int K:{8,16,24,32})for(int W:{1,2,4,8,16}){
            auto &r=report[{K,W}];
            i64 len=0;
            std::vector<int> stack(256);
            std::iota(stack.begin(),stack.end(),0);
            std::vector<bool> used(256);
            for(size_t i=0;i<a.rank.size();i++){
                int z=a.rank[i],w=a.width[i],c=stack[z];
                std::rotate(stack.begin(),stack.begin()+z,stack.begin()+z+1);
                r.all++;
                if(z>=K||w>W){
                    if(w>W)r.wide++;
                    if(len)r.fingers[len]++;
                    len=0;continue;
                }
                if(!len)std::fill(used.begin(),used.end(),false);
                if(!used[c]){r.distinct++;used[c]=true;}
                if(!len)r.live++;
                r.valid++;r.mask+=w;
                len++;
                r.maxlive=std::max(r.maxlive,len);
            }
            if(len)r.fingers[len]++;
        }
    }
    std::cout<<"blocks "<<blocks<<"\nK W valid invalid wider width classes groups max pairs triples quads eights 16\n";
    for(auto &[k,r]:report){
        auto paired=[&](int t){
            auto n=r.valid;
            for(int i=1;i<=r.maxlive;i++)n-=i%t*r.fingers[i];
            return n;
        };
        std::cout<<k.first<<" "<<k.second<<" "<<r.valid<<" "<<r.all-r.valid<<" "<<r.wide<<" "<<r.mask<<" "<<r.distinct<<" "<<r.live<<" "<<r.maxlive;
        for(int i:{2,3,4,8,16})std::cout<<" "<<paired(i);
        std::cout<<"\n";
    }
}
