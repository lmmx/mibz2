#include <algorithm>
#include <cassert>
#include <vector>
#include <cstdint>
#include <string>
#include <iostream>
#include <array>
#include <map>
using namespace std;
using L=long long;
struct T{
    vector<array<int,2>> t;
    int pos=0,leaf=0;
    int read(const string&s,int end){
        if(s.at(pos++)=='x')return ++leaf==end?-2:-1;
        int h=t.size();t.push_back({});
        int a=read(s,end),b=read(s,end);t[h]={a,b};return h;
    }
    T(const string&s,int end){read(s,end);}
    string shape(int q,int k)const{
        if(q<0)return q==-1?"L":"!";
        if(!k)return ".";
        return "("+shape(t[q][0],k-1)+shape(t[q][1],k-1)+")";
    }
    int height(int i)const{
        if(i<0)return 0;
        return 1+max(height(t[i][0]),height(t[i][1]));
    }
    int until(int i)const{
        if(i<0)return i==-2?0:-999;
        return 1+max(until(t[i][0]),until(t[i][1]));
    }
    void paths(int q,int level,vector<int>&d)const{
        if(q>=0){d[q]=level;for(auto j:t[q])paths(j,level+1,d);}
    }
    // Enumerate every low suffix. One row for each possible
    // partially read code. Compare predicates by literal equality.
    L pairs=0,calls=0,flags=0,width=0;
    void check(int k){
        int n=t.size(),len=until(0);
        vector<int>d(n);paths(0,0,d);
        vector<vector<uint16_t>>a(n),b(n),f(n),c(n);
        vector<string> tag;
        for(int i=0;i<n;i++){
            tag.push_back(shape(i,k));
            for(int v=0;v<1<<k;v++){
                int x=i,w=-d[i],mask=0,lastEnd=0;
                for(int j=0;j<k;j++){
                    x=t[x][(v>>(k-j-1))&1];
                    if(x<0){
                        mask|=1<<j;w=j+1;
                        if(x==-2){lastEnd=1;break;}
                        x=0;
                    }
                }
                a[i].push_back(w+32);b[i].push_back(mask);
                f[i].push_back(lastEnd);
                c[i].push_back((w+32)*2+lastEnd);++calls;
            }
        }
        for(int i=0;i<n;i++)for(int j=0;j<i;j++){
            ++pairs;
            if(a[i]==a[j]){assert(b[i]==b[j]);++width;}
            bool same=tag[i]==tag[j]&&(height(i)<=k||d[i]==d[j]);
            assert((c[i]==c[j])==same);
            if(f[i]==f[j]){
                ++flags;
                int r=max(0,k-len);
                for(int v=0;v<1<<k;v++)assert(((b[i][v]^b[j][v])&((1<<r)-1))==0);
                if(k>=len+max(height(i),height(j)))assert(shape(i,32)==shape(j,32));
            }
        }
    }
};
int main(){
    vector<vector<string>>tr(9);tr[1]={"x"};
    L trees=0,p=0,c=0,w=0,f=0;
    for(int n=2;n<=8;n++){
        for(int i=1;i<n;i++)for(auto&a:tr[i])for(auto&b:tr[n-i])tr[n].push_back("+"+a+b);
        for(auto&s:tr[n])for(int t=1;t<=n;t++){
            T r(s,t);++trees;
            for(int k=1;k<=(n<=6?10:8);k++)r.check(k);
            p+=r.pairs;c+=r.calls;w+=r.width;f+=r.flags;
        }
    }
    cout<<"trees "<<trees<<" comparisons "<<p<<" evaluations "<<c<<" widthEqual "<<w<<" flagEqual "<<f<<'\n';
}
