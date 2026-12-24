import sys
root=sys.argv[1]
def ed(f,subs):
    p=root+'/rullst-capital/'+f; s=open(p).read()
    for a,b in subs:
        assert a in s,(f,a); s=s.replace(a,b)
    open(p,'w').write(s)
s=open(root+'/rullst-capital/src/webhook.rs').read()
new='let t = std::time::Instant::now(); let what = format!("{claim:?}"); let r = backend.release(claim).await; if t.elapsed().as_millis() > 500 { eprintln!("\\nSLOW RELEASE {:?}", t.elapsed()); } if let Err(error) = r { eprintln!("\\nRELEASE FAILED {error} after {:?} {what}", t.elapsed());'
if 'let _ = backend.release(claim).await;' in s: s=s.replace('let _ = backend.release(claim).await;',new+'}')
else: s=s.replace('if let Err(error) = backend.release(claim).await {',new)
assert 'SLOW RELEASE' in s
open(root+'/rullst-capital/src/webhook.rs','w').write(s)
ed('src/sql_conflict.rs',[('        attempts += 1;\n    }','        attempts += 1;\n        if attempts > 5 { eprintln!("\\nATTEMPT {attempts} {}", std::any::type_name::<T>()); }\n    }'),
 ('            Self::classify(number, error)','            if !number.is_some_and(|n| CONFLICTS.contains(&n)) { eprintln!("\\nERROR {cause:?}"); }\n            Self::classify(number, error)'),
 ('    match ended {\n        Ok(()) => result,\n        Err(_) =>','    match ended {\n        Ok(()) => result,\n        Err(e) if { eprintln!("\\nEND FAILED {e:?}"); false } => result,\n        Err(_) =>')])
s=open(root+'/rullst-capital/src/webhook/sql.rs').read()
i=s.index('async fn begin_with'); a='.map_err(|_| CapitalError::WebhookReplayStoreUnavailable)'; j=s.index(a,i)
s=s[:j]+'.map_err(|e| { eprintln!("\\nBEGIN FAILED {e:?}"); CapitalError::WebhookReplayStoreUnavailable })'+s[j+len(a):]
open(root+'/rullst-capital/src/webhook/sql.rs','w').write(s)
ed('tests/quota_sql_live_support/webhook_contention.rs',[('                assert!(is_accepted_again(&app, &event).await, "{event}: lost");','''                let t = std::time::Instant::now();
                if !is_accepted_again(&app, &event).await {
                    eprintln!("\\nLOST {event} after {:?}", t.elapsed());
                    for sql in ["SELECT CONCAT_WS(' | ', provider, replay_hash, accepted_at, expires_at, UNIX_TIMESTAMP()) FROM rullst_webhook_replay_claims WHERE provider = 'stripe' AND expires_at > 2 ORDER BY accepted_at DESC LIMIT 30",
                        "SELECT CONCAT_WS(' | ', trx_mysql_thread_id, trx_state, trx_started, NOW(), trx_rows_locked, IFNULL(trx_query, '')) FROM information_schema.INNODB_TRX",
                        "SELECT CONCAT_WS(' | ', ID, COMMAND, TIME, IFNULL(STATE, ''), LEFT(IFNULL(INFO, ''), 120)) FROM information_schema.PROCESSLIST"] {
                        match sqlx::query_scalar::<_, String>(sql).fetch_all(&probe).await { Ok(rows) => for row in rows { eprintln!("\\nSTATE {row}"); }, Err(e) => eprintln!("\\nSTATE {e}") }
                    }
                    for more in 0..15 { if is_accepted_again(&app, &event).await { eprintln!("\\nLATER {event} accepted after {more} {:?}", t.elapsed()); break; } }
                    panic!("{event}: lost");
                }'''),
 ('            let (app, event) = (app.clone(), format!("sub_{round}_{call}"));','            let (app, event) = (app.clone(), format!("sub_{round}_{call}")); let probe = pool.clone();')])
