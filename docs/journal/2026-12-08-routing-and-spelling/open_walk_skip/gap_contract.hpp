// Rightmost source and target, inclusive. Entries span consecutive gaps.
#pragma once
struct Port { int far, width, steps, bytes; };
struct Batch { int x,y,width,steps,bytes; };
int contract(const unsigned char* inside,const int* order,int count,
             Port* in,Port* out,Batch* sink);
