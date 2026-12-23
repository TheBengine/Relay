"""slots/areas.rs is merged by union: takes out what then stands there twice. Prints DIFF where the two differ."""
import re
f='crates/state/src/slots/areas.rs';L=open(f).read().split('\n')
# items: slots and structs
seen={};out=[];i=0
doc=[]
while i<len(L):
    l=L[i]
    m=re.match(r'\s*pub ([A-Z_]+)\(',l); s=re.match(r'pub (struct|enum) (\w+)',l)
    if re.match(r'\s*(///|#\[)',l): doc.append(l);i+=1;continue
    if m or s:
        item=[l]
        if m:
            while not item[-1].rstrip().endswith(';'): i+=1;item.append(L[i])
        elif not l.rstrip().endswith(('}',';')):
            while L[i]!='}': i+=1;item.append(L[i])
        k=m[1] if m else s[2]; body=re.sub(r'\s*///.*','','\n'.join(item))
        if k in seen:
            if seen[k]!=body: print('DIFF',k,'\n--A',seen[k],'\n--B',body)
            doc=[];i+=1;continue
        seen[k]=body;out+=doc+item;doc=[]
    else: out+=doc+[l];doc=[]
    i+=1
open(f, 'w').write('\n'.join(out))


# The same for lines `pub mod name;` in the crates' lib.rs, which are merged by union too.
import glob
for path in glob.glob('crates/*/src/lib.rs'):
    text = open(path).read().split('\n'); known = set(); kept = []
    for line in text:
        if re.fullmatch(r'(pub )?mod \w+;', line):
            if line in known: continue
            known.add(line)
        kept.append(line)
    if kept != text: open(path, 'w').write('\n'.join(kept))
