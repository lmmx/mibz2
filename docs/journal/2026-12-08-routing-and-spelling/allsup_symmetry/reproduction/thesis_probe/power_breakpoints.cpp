#include <cstdio>
#include <vector>
#include <cstdint>
#include <fstream>
#include <iterator>
int main(int argc,char**argv){
  for(int a=1;a<argc;a++){
    std::ifstream f(argv[a],std::ios::binary); std::vector<unsigned char> L((std::istreambuf_iterator<char>(f)),{});
    int n=L.size(); std::vector<uint32_t> C(257,0),lf(n),cur(n),nx(n);
    for(auto c:L) C[c+1]++; for(int i=0;i<256;i++) C[i+1]+=C[i];
    std::vector<uint32_t> seen(C.begin(),C.end()-1);
    for(int i=0;i<n;i++) lf[i]=seen[L[i]]++;
    for(int i=0;i<n;i++) cur[i]=lf[i];
    printf("%s",argv[a]);
    for(int d=1;d<=16;d++){
      if(d>1){ for(int i=0;i<n;i++) nx[i]=lf[cur[i]]; cur.swap(nx);} 
      long b=0; for(int i=0;i+1<n;i++) b+= cur[i+1]!=cur[i]+1;
      if(d==1||d==2||d==4||d==8||d==16) printf(" d%d=%ld",d,b+1);
    }
    printf("\n");
  }
}
