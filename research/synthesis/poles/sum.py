import csv,sys
def table(name,fields):
 data={}
 for row in csv.DictReader(open(name)):
    key=row['k']
    v=data.setdefault(key, [0]+[0]*len(fields))
    assert int(row['i'])==v[0]
    v[0]+=1
    for i,j in enumerate(fields,1):v[i]+=int(row[j])
 print('order',' '.join(fields))
 for c,s in sorted(data.items(),key=lambda t:t[1][fields.index("calls")+1]):
    assert s[0]==431
    print(c,*s[1:])
 return data
if __name__=='__main__':
 table(sys.argv[1],'fresh calls record parent big exact badA badB'.split())
