#pragma once
#include "plan.hpp"
namespace predict {
struct Fence {
    vector<int> images;
    vector<char> split;
    int pieces=0;
    explicit Fence(const ColumnWord& u):images(u.runs.size()),split(u.runs.size()){
        vector<int> size(u.size.size()+1);
        std::partial_sum(u.size.begin(),u.size.end(),size.begin()+1);
        for(int i=0;i<int(u.runs.size());i++){
            auto t=u.runs[i];images[i]=size[t.a];size[t.a]+=t.w;
        }
    }
    void refresh(const ColumnWord& u,const Plan& v){
        vector<vector<std::pair<int,int>>> y(u.size.size());
        int r=int(u.runs.size());pieces=0;
        for(int i=0;i<r;i++)if(v.take[i]){
            auto t=u.runs[i];
            auto& z=y[t.a];
            if(!z.empty()&&z.back().second==images[i])z.back().second+=t.w;
            else{z.push_back({images[i],images[i]+t.w});++pieces;}
        }
        int x=0,j=0;
        std::fill(split.begin(),split.end(),0);
        for(auto& h:y)for(auto e:h){
            while(x+u.runs[j].w<=e.first){x+=u.runs[j].w;++j;}
            while(x<e.second){
                split[j]=1;
                if(x+u.runs[j].w>e.second)break;
                x+=u.runs[j].w;++j;
            }
        }
    }
};
}
