"""Follow the printed steps word for word, by line number, in the printed order."""
import re,sys
t=re.sub(r"\x1b\[[0-9;]*m","",open(sys.argv[1]).read()).splitlines()
p="src/migrations/mod.rs"; L=open(p).read().split("\n"); steps=[]
for l in t:
    if re.match(r"\s*- ",l): steps.append([l.strip()[2:],[]])
    elif steps and l.strip().startswith("Docs"): break
    elif steps: steps[-1][1].append(l.strip())
for head,code in steps:
    n=re.search(r"on line (\d+)",head); n=n and int(n[1])-1
    if head.startswith("After the declaration"): L[n+1:n+1]=code
    elif head.startswith("After `"):
        x=head.split("`")[1]; at=L[n].index(x)+len(x); L[n]=L[n][:at]+" ".join(code)+L[n][at:]
    elif head.startswith("Between"): L[n]=L[n].replace("vec![","vec!["+" ".join(code),1)
    elif head.startswith("At the top"): L[0:0]=code
    else: print("BY HAND:",head,code)
open(p,"w").write("\n".join(L)); print("\n".join(L))
