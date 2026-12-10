// cross-check the C++ port against phi_paths.py stats on given columns (read from stdin: one column string per line)
#include <array>
#include <iostream>
#include <string>
#include "gapcontract.hpp"
int main(){ std::string col; while(std::cin>>col){ int n=col.size(); std::vector<std::array<long long,3>> runs; // (symbol,start,len)
    std::vector<std::array<long long,3>> rr; for(int i=0;i<n;){int j=i; while(j<n&&col[j]==col[i]) j++; rr.push_back({col[i],i,j-i}); i=j;}
    std::map<long long,long long> cnt; for(char c:col) cnt[c]++; std::map<long long,long long> base; long long s=0; for(auto&kv:cnt){base[kv.first]=s; s+=kv.second;}
    std::vector<std::array<long long,3>> bands; for(auto&r:rr){ bands.push_back({base[r[0]],r[1],r[2]}); base[r[0]]+=r[2]; }
    GStats g=gap_contract(bands); std::cout<<col<<" "<<g.b<<" "<<g.s<<" "<<g.ties<<" "<<g.strict<<" "<<g.phases<<"\n"; } }
