#define main census_main
#include "census.cpp"
#undef main
int main(){Graph g;std::cin>>g.m>>g.mark;g.n=g.m;g.succ.resize(g.m);for(auto &x:g.succ)std::cin>>x;g.len.assign(g.m,1);g.text.assign(g.m,'x');g.pos.resize(g.m);int x=g.mark;for(int p=0;p<g.m;++p){g.pos[x]=p;x=g.succ[x];}std::vector<std::pair<char,int>>events;simulate(g,0,0,16,4,nullptr,true,&events);for(auto e:events)std::cout<<e.first<<' '<<e.second<<'\n';}
