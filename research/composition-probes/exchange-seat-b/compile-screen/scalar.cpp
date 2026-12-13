#include <array>
#include <cassert>
#include <cstdint>
#include <string>
#include <vector>
using namespace std;
using Byte=unsigned char;
struct Word { int offset,length; };
#include "after.hpp"
extern "C" Word price(After& a,const char* p,int n,bool delimiter) {
    return a.compile(p,n,delimiter);
}
