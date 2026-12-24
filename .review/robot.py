"""Follow the printed steps. mode literal: put the text right after the named text.
mode comma: also keep the list valid by moving a missing comma."""
import re,sys
out,mode=open(sys.argv[1]).read(),sys.argv[2]
p="src/migrations/mod.rs"; s=open(p).read()
for add,after in re.findall(r"- add `([^`]+)` after `([^`]+)` on line \d+",out):
    at=s.index(after)+len(after)
    if add.startswith("pub mod"): s=s[:at]+"\n"+add+s[at:]
    elif mode=="literal": s=s[:at]+" "+add+s[at:]
    elif s[at]==",": s=s[:at+1]+" "+add+s[at+1:]
    else: s=s[:at]+", "+add+s[at:]
open(p,"w").write(s); print(s)
