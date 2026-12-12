"""Record already visited positions and source widths, no change in control flow."""
from pathlib import Path
import sys
p=Path(sys.argv[1])
s=p.read_text()
for key,obs in [
 ('struct Loose:Ends {','vector<std::pair<int,int>> rows; vector<int> widths{0}; int current=0;'),
 ('int letter(int x,int c,int y){','widths.push_back(current);'),
 ('void link(int j,int k,int c){','rows.emplace_back(i,k);'),
 ('bool event(int c,int w){','current=w;')]:
 assert s.count(key)==1
 s=s.replace(key,key+'\n        '+obs)
p.write_text(s)
