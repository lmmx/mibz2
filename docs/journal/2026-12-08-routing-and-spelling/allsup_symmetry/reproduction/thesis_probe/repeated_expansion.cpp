// Repeated-expansion census on Open's retained-row words, with bzip2 RLE1 entering state.
// Retained rows: rows in maximal L-runs of width <= 16, plus the primary's successor start.
#include <cstdio>
#include <vector>
#include <string>
#include <cstdint>
#include <fstream>
#include <iterator>
#include <unordered_map>
#include <unordered_set>
using namespace std;
int main(int argc,char**argv){
  long V=0,N=0,distinctW=0,distinctWB=0,distinctS=0,repS_bytes=0,repW_bytes=0;
  long Vlong=0,Blong=0,repWlong_b=0,repSlong_b=0;
  for(int a=1;a+1<argc;a+=2){
    ifstream f(argv[a],ios::binary); vector<unsigned char> L((istreambuf_iterator<char>(f)),{});
    int n=L.size(); int p=atoi(argv[a+1]);
    vector<uint32_t> C(257,0),psi(n); for(auto c:L) C[c+1]++; for(int i=0;i<256;i++) C[i+1]+=C[i];
    vector<uint32_t> seen(C.begin(),C.end()-1); for(int i=0;i<n;i++) psi[seen[L[i]]++]=i;
    vector<char> ret(n,0);
    for(int i=0;i<n;){int j=i; while(j<n&&L[j]==L[i]) j++; if(j-i<=16) for(int k=i;k<j;k++) ret[k]=1; i=j;}
    // walk
    vector<int> order; order.reserve(n); int x=psi[p];
    for(int k=0;k<n;k++){ order.push_back(x); x=psi[x]; }
    ret[order[0]]=1; // the walk's start acts as an anchor
    unordered_set<string> W; unordered_set<string> S;
    int prev=-1,cnt=0; // RLE1 state before each byte
    string w; int sprev=-1,scnt=0;
    auto flush=[&](){ if(w.empty()) return; V++; bool longw=w.size()>16; if(longw){Vlong++;Blong+=w.size();}
      string key=to_string(sprev)+":"+to_string(min(scnt,4))+"|"+w;
      if(W.insert(w).second){distinctW++;distinctWB+=w.size();} else {repW_bytes+=w.size(); if(longw) repWlong_b+=w.size();}
      if(S.insert(key).second) distinctS++; else {repS_bytes+=w.size(); if(longw) repSlong_b+=w.size();}
      w.clear(); };
    for(int k=0;k<n;k++){ int r=order[k]; if(ret[r]){ flush(); sprev=prev; scnt=cnt; }
      unsigned char c=L[r]; w.push_back((char)c);
      if(cnt==4){prev=-1;cnt=0;} else if(c==prev) cnt++; else {prev=c;cnt=1;} }
    flush(); N+=n;
  }
  printf("bytes %ld visits(words) %ld distinct_words %ld (bytes %ld)\n",N,V,distinctW,distinctWB);
  printf("repeated word bytes %ld (%.3f of n); repeated (RLE1 state, word) bytes %ld (%.3f)\n",repW_bytes,(double)repW_bytes/N,repS_bytes,(double)repS_bytes/N);
  printf("long words (>16B): visits %ld bytes %ld; repeated long bytes %ld (%.3f of long); with RLE1 state %ld (%.3f)\n",Vlong,Blong,repWlong_b,(double)repWlong_b/Blong,repSlong_b,(double)repSlong_b/Blong);
}
