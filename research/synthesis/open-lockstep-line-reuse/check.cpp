#define main census_main
#include "census.cpp"
#undef main
int main(){
 // Independent literal MRU list checks the logarithmic reuse instrument.
 std::mt19937 rng(115);long long touches=0,cases=0,jumps=0,sourceCases=0,sourceJobs=0;
 for(int run=0;run<100;++run){Stack fast(1000,50);std::vector<int> slow;
  for(int i=0;i<1000;++i){int line=rng()%50;auto it=std::find(slow.begin(),slow.end(),line);int expected=it==slow.end()?-1:it-slow.begin();if(fast.distance(line)!=expected||fast.touch(line)!=expected)throw std::runtime_error("stack mismatch");if(it!=slow.end())slow.erase(it);slow.insert(slow.begin(),line);++touches;}
 }
 for(int run=0;run<100;++run){SetCache fast;std::vector<int> slow;
  for(int i=0;i<1000;++i){int line=(rng()%50)*1024;auto it=std::find(slow.begin(),slow.end(),line);bool absent=it==slow.end();if(fast.miss(line)!=absent||fast.touch(line)!=absent)throw std::runtime_error("set cache mismatch");if(!absent)slow.erase(it);slow.insert(slow.begin(),line);if(slow.size()>4)slow.pop_back();}
 }
 for(int n=2;n<=13;++n)for(int bits=0;bits<(1<<n);++bits){
  std::vector<int>L(n),count(2);for(int i=0;i<n;++i)++count[L[i]=(bits>>i)&1];int offset[2]={0,count[0]},used[2]={0,0};Column c;c.n=n;c.primary=0;
  for(int i=0;i<n;){int end=i+1;while(end<n&&L[end]==L[i])++end;c.runs.push_back(Run{i,offset[L[i]]+used[L[i]],end-i,L[i]});used[L[i]]+=end-i;i=end;}
  for(int primary=0;primary<n;++primary){c.primary=primary;for(int limit:{1,4,16}){
   try{Graph g(c,limit);for(int ac:{1,2,4,16})for(int align:{0,15}){for(bool source:{false,true}){auto b=simulate(g,0,align,ac,4,nullptr,source);for(int mode:{1,2}){auto r=simulate(g,mode,align,ac,4,&b,source);if(source){sourceJobs+=r.c.jumps;++sourceCases;}else{jumps+=r.c.jumps;++cases;}}}}}
   catch(const std::runtime_error&e){if(std::string(e.what())!="nonprimitive cycle")throw;}
  }}
 }
 std::cout<<"stack_touches="<<touches<<" set_cache_touches=100000 primitive_policy_cases="<<cases<<" audited_jobs="<<jumps<<" source_control_cases="<<sourceCases<<" source_control_jobs="<<sourceJobs<<'\n';
}
