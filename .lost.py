import re,sys
root=sys.argv[1]
p=root+'/rullst-capital/src/webhook.rs'; s=open(p).read()
if 'let _ = backend.release(claim).await;' in s:
    s=s.replace('let _ = backend.release(claim).await;','let t = std::time::Instant::now(); if let Err(e) = backend.release(claim).await { eprintln!("RELEASE FAILED {e} after {:?}", t.elapsed()); } else if t.elapsed().as_millis() > 1500 { eprintln!("SLOW RELEASE {:?}", t.elapsed()); }')
else:
    a='if let Err(error) = backend.release(claim).await {'
    assert a in s
    s=s.replace(a,'let t = std::time::Instant::now(); let r = backend.release(claim).await; if t.elapsed().as_millis() > 1500 { eprintln!("SLOW RELEASE {:?}", t.elapsed()); } if let Err(error) = r { eprintln!("RELEASE FAILED {error} after {:?}", t.elapsed());')
open(p,'w').write(s)
p=root+'/rullst-capital/src/sql_conflict.rs'; s=open(p).read()
a='        attempts += 1;\n    }'
assert a in s
s=s.replace(a,'        attempts += 1;\n        if attempts > 6 { eprintln!("ATTEMPT {attempts} {}", std::any::type_name::<T>()); }\n    }')
open(p,'w').write(s)
p=root+'/rullst-capital/tests/quota_sql_live_support/webhook_contention.rs'; s=open(p).read()
s=s.replace('                assert!(is_accepted_again(&app, &event).await, "{event}: lost");','                let t = std::time::Instant::now(); let ok = is_accepted_again(&app, &event).await; if !ok || t.elapsed().as_millis() > 1500 { eprintln!("RETRY {event} accepted {ok} after {:?}", t.elapsed()); } assert!(ok, "{event}: lost");')
open(p,'w').write(s)
