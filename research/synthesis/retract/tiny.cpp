#include "cone.hpp"
#include <random>
using namespace back;
struct Example {
    vector<int> code,pos,which;
    vector<Tree> trees;
    vector<int> bits=vector<int>(32);
    int prefix(int p,int d)const{
        int u=0;
        for(int i=0;i<d;i++)u=2*u+bits.at(p+i);
        return u;
    }
    void push(int s){
        auto& t=trees.at(which.at(code.size()/50));
        pos.push_back(bits.size());code.push_back(s);
        for(int i=t.lengths[s]-1;i>=0;i--)bits.push_back((t.codes[s]>>i)&1);
    }
};
using Data=std::tuple<int,int,int>;
int main(){
    std::mt19937 r(112977);
    long long runs=0,levels=0,starts=0;
    for(int trial=0;trial<3600;trial++){
        Example b;
        b.trees.emplace_back(vector<int>{1,2,3,3});
        b.trees.emplace_back(vector<int>{3,3,1,2});
        b.trees.emplace_back(vector<int>{2,2,2,2});
        b.trees.emplace_back(vector<int>{3,2,3,1});
        int n=trial<2187?8:1+r()%124;
        int lo=r()%n,hi=n-1+r()%13;
        for(int i=0;i<=hi;i+=50)b.which.push_back(trial<2187?0:r()%4);
        int u=trial;
        for(int i=1;i<n;i++){
            b.push(trial<2187?u%3:r()%3);
            u/=3;
        }
        b.push(3);b.pos.push_back(b.bits.size());
        vector<In> a;
        for(auto&t:b.trees)a.emplace_back(t);
        int seen=0;
        run(b,a,lo,hi,0,[&](int i,const vector<State>& v,int match,const Probe&){
            seen++;levels++;
            int f=b.pos.front(),c=f;
            for(int j=0;j<i;j++){
                auto& t=b.trees[b.which[j/50]];
                f+=*std::min_element(t.lengths.begin(),t.lengths.end()-1);
                c+=*std::max_element(t.lengths.begin(),t.lengths.end()-1);
            }
            vector<Data> gold,got;
            int common=n;
            for(int x=f;x<=c&&x<b.pos.back();x++){
                starts++;
                int y=x;
                vector<int> ss,ps;
                for(int j=i;j<=hi;j++){
                    auto&t=b.trees[b.which[j/50]];
                    int s=0;
                    while(s<4&&(y+t.lengths[s]>b.pos.back()||b.prefix(y,t.lengths[s])!=t.codes[s]))s++;
                    if(s==4)break;
                    ps.push_back(y);ss.push_back(s);y+=t.lengths[s];
                    if(s==3){
                        if(y==b.pos.back()&&j>=lo){
                            int d=0;
                            for(int k=j-i;k>=0&&d<n&&ps[k]==b.pos[n-1-d]&&ss[k]==b.code[n-1-d];k--)d++;
                            common=std::min(d,common);
                            gold.emplace_back(x,d,j-i+1);
                        }
                        break;
                    }
                }
            }
            for(auto e:v)got.emplace_back(e.x,e.m,e.depth);
            std::sort(got.begin(),got.end());
            assert(gold==got&&common==match);
            return true;
        });
        assert(seen==lo+1);
        runs++;
    }
    std::cout<<"streams "<<runs<<" states "<<levels<<" forward launches "<<starts<<"\n";
}
