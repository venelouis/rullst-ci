//! ad hoc: contract epoch
use rullst::server::{Form, HeaderMap, StatusCode};
fn code(k:&str)->String{rullst::security::runtime::generate_totp_code(k).unwrap()}
async fn exec(sql:&str){rullst::db::sqlx::query(rullst::db::sqlx::AssertSqlSafe(sql)).execute(rullst::orm::Orm::pool().unwrap()).await.unwrap();}
#[tokio::test]
async fn epoch_contract(){
    rullst::orm::Orm::init("sqlite::memory:").await.unwrap();
    for m in crate::migrations::get_migrations(){m.up().await.unwrap();}
    exec("INSERT INTO users (name,email) VALUES ('E','e@example.test')").await;
    let id=crate::auth_contract::find_account_by_email("e@example.test").await.unwrap().unwrap().id;
    let k=rullst::security::runtime::generate_mfa_secret();
    exec(&format!("INSERT INTO user_mfa_factors (user_id,secret,confirmed) VALUES ({id},'{k}',1)")).await;
    for (ended,late) in [(true,false),(true,true),(false,false)]{
        crate::auth_contract::LATE.store(late, std::sync::atomic::Ordering::SeqCst);
        exec("UPDATE user_mfa_factors SET last_accepted_step = NULL").await;
        let r=super::second_step(id,"/dashboard").await.unwrap().unwrap();
        let c=r.headers()["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_owned();
        if ended && !late {crate::auth_contract::end_sessions(id).await.unwrap();}
        let mut h=HeaderMap::new(); h.insert("cookie",c.parse().unwrap());
        let a=super::challenge_submit(h,None,None,Form(super::MfaCodeForm{code:code(&k)})).await;
        let session=a.headers().get_all("set-cookie").iter().any(|v|v.to_str().unwrap().starts_with("rullst_session="));
        println!("EPOCH ended={ended} late={late} status={} session={session}",a.status());
        assert_eq!(session,!ended);
        assert_eq!(a.status(), if ended {StatusCode::BAD_REQUEST} else {StatusCode::SEE_OTHER});
    }
}
