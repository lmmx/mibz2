#include <cstdio>
#include <vector>
#include <cstdint>
#include <fstream>
#include <iterator>
int main(int argc,char**argv){
  long S=0,co=0,co2=0;
  for(int a=1;a<argc;a++){
    std::ifstream f(argv[a],std::ios::binary); std::vector<unsigned char> L((std::istreambuf_iterator<char>(f)),{});
    int n=L.size(); std::vector<uint32_t> C(257,0),lf(n),inv(n); std::vector<char> single(n,0);
    for(auto c:L) C[c+1]++; for(int i=0;i<256;i++) C[i+1]+=C[i];
    std::vector<uint32_t> seen(C.begin(),C.end()-1);
    for(int i=0;i<n;i++){ lf[i]=seen[L[i]]++; inv[lf[i]]=i; }
    for(int i=0;i<n;i++) single[i]=(i==0||L[i-1]!=L[i])&&(i+1==n||L[i+1]!=L[i]);
    for(int x=0;x<n;x++) if(single[x]){ S++;
      bool hit=false,hit2=false;
      for(int d:{-1,1}){ long z=(long)lf[x]+d; if(z<0||z>=n) continue; int y=inv[z]; if(single[y]){hit=true;
          // do they stay adjacent one more step?
          long a1=lf[lf[x]], b1=lf[z]; if(b1-a1==d) hit2=true; } }
      co+=hit; co2+=hit2; }
  }
  printf("singletons %ld image-adjacent to another singleton %ld (%.3f); and still adjacent next step %ld (%.3f)\n",S,co,(double)co/S,co2,(double)co2/S);
}
