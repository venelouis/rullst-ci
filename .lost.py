import sys
root=sys.argv[1]
p=root+'/rullst-capital/src/webhook.rs'; s=open(p).read()
new='let t = std::time::Instant::now(); let r = backend.release(claim).await; if t.elapsed().as_millis() > 1000 { eprintln!("\\nSLOW RELEASE {:?}", t.elapsed()); } if let Err(error) = r { eprintln!("\\nRELEASE FAILED {error} after {:?}", t.elapsed());'
if 'let _ = backend.release(claim).await;' in s: s=s.replace('let _ = backend.release(claim).await;',new+'}')
else:
    a='if let Err(error) = backend.release(claim).await {'; assert a in s; s=s.replace(a,new)
open(p,'w').write(s)
p=root+'/rullst-capital/src/sql_conflict.rs'; s=open(p).read()
a='        attempts += 1;\n    }'; assert a in s
s=s.replace(a,'        attempts += 1;\n        if attempts > 6 { eprintln!("\\nATTEMPT {attempts}"); }\n    }')
a='            Self::classify(number, error)'; assert a in s
s=s.replace(a,'            if !number.is_some_and(|n| CONFLICTS.contains(&n)) { eprintln!("\\nERROR {cause}"); }\n'+a)
open(p,'w').write(s)
p=root+'/rullst-capital/tests/quota_sql_live_support/webhook_contention.rs'; s=open(p).read()
a='                assert!(is_accepted_again(&app, &event).await, "{event}: lost");'; assert a in s
s=s.replace(a,'                let t = std::time::Instant::now(); let ok = is_accepted_again(&app, &event).await; if !ok || t.elapsed().as_millis() > 2000 { eprintln!("\\nRETRY {event} accepted {ok} after {:?}", t.elapsed()); } assert!(ok, "{event}: lost");')
assert 'for _ in 0..100 {' in s
s=s.replace('for _ in 0..100 {','for _ in 0..1500 {').replace('const ROUNDS: usize = 100;','const ROUNDS: usize = 25;')
open(p,'w').write(s)
