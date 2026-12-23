import json,subprocess,re,sys,html
d=sys.argv[1]; form=open(d+'/form.html').read(); js=open('rullst-nexus/assets/nexus.js').read()
page='''<!doctype html><meta charset=utf-8><body><div id="nexus-toast"></div><dialog id="nexus-modal"><div id="nexus-modal-body"></div></dialog>
<template id=f>'''+form+'''</template><script>window.calls=[];window.nextStatus=200;window.fetch=(u,o)=>{calls.push([u,o.body||""]);const s=nextStatus;return Promise.resolve(new Response(s==200?"ok":"Invalid F form: field `owner` still contains text masked",{status:s,headers:{"content-type":"text/plain"}}))};</script>
<script>'''+js+'''</script><script>
const out=[];const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const set=(n,v)=>{const c=document.querySelector(`#nexus-record-form [name="${n}"]:not([type=hidden])`);c.value=v;c.dispatchEvent(new Event("input",{bubbles:true}))};
const pick=i=>{const c=document.querySelector('#nexus-record-form select[name="owner"]');c.selectedIndex=i;c.dispatchEvent(new Event("change",{bubbles:true}))};
async function run(label,status,f){calls.length=0;nextStatus=status;document.getElementById("nexus-modal-body").replaceChildren(document.getElementById("f").content.cloneNode(true));const m=document.getElementById("nexus-modal");if(!m.open)m.showModal();f();document.querySelector("[data-nexus-save]").click();await sleep(50);out.push({label,body:calls.map(c=>c[1]),url:calls.map(c=>c[0]),toast:document.getElementById("nexus-toast").textContent,open:m.open});if(m.open)m.close()}
(async()=>{
const v=n=>document.querySelector(`#nexus-record-form [name="${n}"]:not([type=hidden])`).value;
await run("title",200,()=>set("title","new"));
await run("title+same-mask option",422,()=>{set("title","new2");pick(1)});
await run("other masked option",422,()=>pick(2));
await run("unmasked option",200,()=>pick(3));
await run("nothing",200,()=>{});
await run("touched and put back",200,()=>{const o=v("email");set("email","x");set("email",o)});
await run("number last digit",422,()=>set("num",v("num").slice(0,-1)));
await run("notes other words",422,()=>set("notes",v("notes").replace("call","ask")));
await run("notes full values",200,()=>set("notes","ask bob@example.com\\nnow **bold**"));
const p=document.createElement("pre");p.id="result";p.textContent=JSON.stringify(out);document.body.append(p)})();
</script>'''
open(d+'/page.html','w').write(page)
dom=subprocess.run(['google-chrome','--headless=new','--no-sandbox','--disable-gpu','--virtual-time-budget=8000','--dump-dom','file://'+d+'/page.html'],capture_output=True,text=True,timeout=90).stdout
r=json.loads(html.unescape(re.search(r'<pre id="result">(.*?)</pre>',dom,re.S).group(1)))
with open(d+'/bodies.txt','w') as f:
    for x in r:
        print('JS',json.dumps(x,ensure_ascii=False))
        for b in x['body']: f.write(x['label']+'\t'+b+'\n')
