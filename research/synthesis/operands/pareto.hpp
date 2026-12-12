#pragma once
#include "census.hpp"
namespace receipt {
using Profile=array<int,8>;
inline bool fits(const Profile &a,const Profile &b) {
    for(int d=1;d<=7;d++)if(a[d]>b[d])return false;
    return true;
}
inline Profile join(Profile a,const Profile&b) {
    for(int d=1;d<=7;d++)a[d]=max(a[d],b[d]);
    return a;
}
struct Capacity {
    Profile w[8]{};
    vector<Profile> front;
    Profile lower{};
    explicit Capacity(const Ceiling &q) {
        int a[8][8]{};a[0][0]=1;
        for(int b=1;b<=6;b++)for(int k=1;k<=b;k++)
            for(int d=1;d<=b;d++)a[k][b]+=q.n[d]*a[k-1][b-d];
        for(int n=1;n<=7;n++)for(int d=1;d<=7;d++)
            w[n][d]=a[n-1][7-d];
        for(auto &v:q.t){
            auto x=v.by;
            if(any_of(front.begin(),front.end(),[&](auto u){return fits(x,u);})) continue;
            erase_if(front,[&](auto u){return fits(u,x);});
            front.push_back(x);
        }
        for(auto v:front)lower=join(lower,demand(v));
    }
    Profile demand(const Profile &v)const{
        Profile ans{};
        for(int n=1;n<=7;n++)for(int i=1;i<=7;i++)ans[n]+=v[i]*w[n][i];
        return ans;
    }
    static int cost(const Profile &p,int grain=8){
        int n=1;
        for(int i=1;i<=7;i++)n+=(p[i]+grain-1)/grain;
        return n*grain;
    }
    // Explore partitions of incomparable profiles only, one new bank
    // permitted after the already-open ones. Use the exact lower bound
    // for the future profiles, and cap search at the token alphabet.
    struct Solution {
        vector<Profile> bank;
        int trials=0;
        int least=10000;
    };
    Solution solve(int grain,int limit=256)const{
        Solution ans;
        if(cost(lower,grain)>limit)return ans;
        vector<Profile> bank(front.size());
        for(int cap=1;cap<=int(front.size());cap++){
            auto search=[&](auto self,int i,int have,Profile need)->bool{
                ++ans.trials;
                if(i==int(front.size())){
                    ans.bank.assign(bank.begin(),bank.begin()+have);
                    ans.least=cost(need,grain);
                    return true;
                }
                for(int k=0;k<=have&&k<cap;k++){
                    auto prev=bank[k],u=join(prev,front[i]);
                    auto h=join(need,demand(u));
                    if(cost(h,grain)>limit)continue;
                    bank[k]=u;
                    if(self(self,i+1,max(have,k+1),h))return true;
                    bank[k]=prev;
                }
                return false;
            };
            if(search(search,0,0,lower))return ans;
        }
        abort();
    }
};
} // namespace receipt
