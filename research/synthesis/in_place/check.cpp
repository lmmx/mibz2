#include "masks.hpp"
#include <random>
namespace shuffle_group{const Maps book;}
using namespace shuffle_group;
namespace {
std::mt19937 rng(53771);
long queries=0,events=0;
void run(int count,const vector<unsigned>&fixed){
    Bytes alpha(256);std::iota(alpha.begin(),alpha.end(),0);
    std::shuffle(alpha.begin(),alpha.end(),rng);
    vector<D> target(count*3+8),slow;
    Writing w;w.init(alpha,target.data());
    int leading=1,place=1;
    auto append=[&](unsigned s){
        if(s<2)leading+=(s+1)*place,place*=2;
        else{
            slow.push_back((unsigned(alpha[0])<<24)+leading);
            std::rotate(alpha.begin(),alpha.begin()+s-1,alpha.begin()+s);
            leading=1;place=1;
        }
    };
    for(int i=0;i<count;i++){
        Element e;
        int n=fixed.empty()?1+rng()%3:fixed.size();
        for(int j=0;j<n;j++){
            unsigned s=fixed.empty()?(place>=32768?2:(rng()%4?rng()%28:2+rng()%255)):fixed[j];
            if(e.accept(s,1)){append(s);events++;}
            else{
                if(e.count)w.put(e.data());
                w.single(s);append(s);events++;
                e={};
            }
        }
        if(e.count)w.put(e.data());
        assert(w.row.snapshot(256)==alpha&&int(w.width)==leading&&w.p-target.data()==int(slow.size()));
        if(!slow.empty())assert(w.p[-1]==slow.back());
        queries++;
    }
    auto ends=w.finish(target.data());
    slow.push_back((unsigned(alpha[0])<<24)+leading);slow[0]--;
    assert(std::equal(ends.first,ends.second,slow.begin()+(!(slow[0]&0xffffff)),slow.end()));
}
}
int main(){
    for(unsigned i=0;i<28;i++)for(unsigned j=0;j<28;j++)for(unsigned k=0;k<28;k++)run(1,{i,j,k});
    for(int i=0;i<256;i++)run(1024,{});
    std::cout<<queries<<" groups "<<events<<" events verified\n";
}
