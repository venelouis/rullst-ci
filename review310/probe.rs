//! Review harness for the generated second step: a settable clock, a log of
//! every code that reaches `verify_second_factor`, and checks of the limits
//! through the generated application's own router.
use rullst::db::{Orm, sqlx};
use rullst::server::{Body, Request, Response, StatusCode};
use std::sync::atomic::{AtomicI64, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

type App = rullst::web::axum::Router;
const CSRF: &str = "reviewcsrftokenreviewcsrf";
const PASSWORD: &str = "correct-horse-battery";
/// Wrong codes that say where they were sent.
const STEP_UP: &str = "100001";
const LOGIN: &str = "200002";

static CLOCK: AtomicI64 = AtomicI64::new(0);
static CHECKED: Mutex<Vec<(i32, i64, char)>> = Mutex::new(Vec::new());

/// The clock of challenge.rs.
pub fn now() -> i64 {
    CLOCK.load(Ordering::SeqCst)
}
/// Called first in `verify_second_factor`.
pub fn checked(user: i32, code: &str) {
    let source = match code {
        STEP_UP => 's',
        LOGIN => 'l',
        _ => 'v',
    };
    CHECKED.lock().unwrap().push((user, now(), source));
}
fn drain(user: i32) -> Vec<(i64, char)> {
    let mut log = CHECKED.lock().unwrap();
    let mine = log.iter().filter(|e| e.0 == user).map(|e| (e.1, e.2)).collect();
    log.retain(|e| e.0 != user);
    mine
}
fn wrong(log: &[(i64, char)]) -> usize {
    log.iter().filter(|e| e.1 != 'v').count()
}
fn steps(log: &[(i64, char)]) -> usize {
    log.iter().filter(|e| e.1 == 's').count()
}
/// The most wrong codes checked in any 300 seconds.
fn densest(log: &[(i64, char)]) -> usize {
    let mut times: Vec<i64> = log.iter().filter(|e| e.1 != 'v').map(|e| e.0).collect();
    times.sort_unstable();
    (0..times.len())
        .map(|i| times[i..].iter().take_while(|t| **t < times[i] + 300).count())
        .max()
        .unwrap_or(0)
}

async fn send(app: &App, method: &str, uri: &str, cookies: &[&str], form: &str) -> Response {
    static PEER: AtomicU32 = AtomicU32::new(1);
    let n = PEER.fetch_add(1, Ordering::Relaxed);
    let peer = std::net::SocketAddr::from(([10, (n >> 16) as u8, (n >> 8) as u8, n as u8], 40_000));
    let csrf = format!("rullst_csrf={CSRF}");
    let mut all = vec![csrf.as_str()];
    all.extend_from_slice(cookies);
    let mut request = Request::builder().method(method).uri(uri).header("cookie", all.join("; "));
    if method == "POST" {
        request = request
            .header("content-type", "application/x-www-form-urlencoded")
            .header("x-csrf-token", CSRF);
    }
    let mut request = request.body(Body::from(form.to_owned())).unwrap();
    request.extensions_mut().insert(rullst::web::axum::extract::ConnectInfo(peer));
    app.clone().oneshot(request).await.unwrap()
}
async fn post(app: &App, uri: &str, cookies: &[&str], form: &str) -> Response {
    send(app, "POST", uri, cookies, form).await
}
async fn text(response: Response) -> String {
    let bytes = rullst::web::axum::body::to_bytes(response.into_body(), 1 << 20).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}
fn cookie(response: &Response, name: &str) -> Option<String> {
    response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok()?.split(';').next())
        .find(|p| p.starts_with(&format!("{name}=")) && p.len() > name.len() + 1)
        .map(str::to_owned)
}
fn challenge(response: &Response) -> Option<String> {
    cookie(response, "rullst_mfa_challenge")
}
fn session_of(response: &Response) -> Option<String> {
    cookie(response, "rullst_session")
}
fn dialect(sql: &str) -> String {
    super::factor::dialect(sql).unwrap()
}
async fn execute(sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql)).execute(Orm::pool().unwrap()).await.unwrap();
}
async fn row(user: i32) -> Option<(i32, i64)> {
    let sql = dialect("SELECT attempts, expires_at FROM mfa_challenges WHERE user_id = ?");
    sqlx::query_as(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(i64::from(user))
        .fetch_optional(Orm::pool().unwrap())
        .await
        .unwrap()
}

struct Account {
    id: i32,
    email: String,
    password: String,
    key: String,
}
impl Account {
    async fn user(&self) -> crate::models::user::User {
        crate::models::user::User::find(self.id).await.unwrap().unwrap()
    }
    /// A session that did not pass the sign-in form.
    async fn session(&self) -> String {
        let headers = rullst::server::HeaderMap::new();
        let cookie = crate::middlewares::auth_middleware::start_session(&self.user().await, &headers).await;
        cookie.unwrap().split(';').next().unwrap().to_owned()
    }
    /// The current code, usable again.
    async fn code(&self) -> String {
        execute(&format!("UPDATE user_mfa_factors SET last_accepted_step = NULL WHERE user_id = {}", self.id)).await;
        rullst::security::runtime::generate_totp_code(&self.key).unwrap()
    }
    async fn enroll(&self) {
        execute(&format!("DELETE FROM user_mfa_factors WHERE user_id = {}", self.id)).await;
        execute(&format!("INSERT INTO user_mfa_factors (user_id, secret, confirmed) VALUES ({}, '{}', 1)", self.id, self.key)).await;
    }
    async fn enrolled(&self) -> bool {
        super::is_enrolled(self.id).await.unwrap()
    }
    /// The first factor without Argon2: the hook `login_submit` calls.
    async fn first_factor(&self) -> Option<String> {
        let user = self.user().await;
        match super::second_step_at(user.id, user.session_epoch, "/dashboard").await {
            Ok(Some(response)) => challenge(&response),
            Ok(None) => panic!("not enrolled"),
            Err(_) => None,
        }
    }
    async fn login(&self, app: &App) -> Response {
        post(app, "/login", &[], &format!("email={}&password={}", self.email, self.password)).await
    }
}
async fn submit(app: &App, challenge: &str, code: &str) -> Response {
    post(app, "/login/mfa", &[challenge], &format!("code={code}")).await
}
async fn disable(app: &App, session: &str, code: &str) -> StatusCode {
    post(app, "/account/security/mfa/disable", &[session], &format!("code={code}")).await.status()
}

struct Lcg(u64);
impl Lcg {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

async fn account(app: &App, name: &str) -> Account {
    let email = format!("{name}@example.test");
    let form = format!("name=Review&email={email}&password={PASSWORD}");
    let answer = post(app, "/register", &[], &form).await;
    assert_eq!(answer.status(), StatusCode::SEE_OTHER, "register {name}");
    let id = crate::models::user::User::find_by_email(&email).await.unwrap().unwrap().id;
    let account = Account { id, email, password: PASSWORD.to_owned(), key: rullst::security::runtime::generate_mfa_secret() };
    account.enroll().await;
    account
}

/// Random sequences of every action of one account, one after the other. The
/// row is compared with a model after each: attempts are only lowered by a
/// valid step-up (by its own one) or by the end of the row.
async fn sequences(app: &App, reviewed: bool) {
    let (max, step_up) = (5, if reviewed { 2 } else { 5 });
    let mut worst_span = 0;
    let mut worst_row = 0;
    let mut shortest = i64::MAX;
    let mut mismatches = Vec::new();
    let mut operations = 0;
    let mut checked_codes = 0;
    for seed in 0..std::env::var("SEQUENCES").map_or(60, |v| v.parse().unwrap()) {
        let mut account = account(app, &format!("seq{seed}")).await;
        let mut random = Lcg(seed * 7919 + 17);
        CLOCK.store(1_900_000_000 + seed as i64 * 1_000_000, Ordering::SeqCst);
        let mut model: Option<(i32, i64)> = None;
        let mut born = 0;
        let mut in_row = 0usize;
        let mut whole = Vec::new();
        let mut cookies: Vec<String> = Vec::new();
        let mut newest: Option<String> = None;
        let mut session = account.session().await;
        for _ in 0..60 {
            operations += 1;
            let pause = [0, 0, 0, 1, 29, 60, 150, 298, 299, 300, 301][random.below(11) as usize];
            CLOCK.fetch_add(pause, Ordering::SeqCst);
            let t = now();
            if model.is_some_and(|m| m.1 <= t) {
                let life = model.unwrap().1 - born;
                shortest = shortest.min(life);
                model = None;
                newest = None;
                worst_row = worst_row.max(in_row);
                in_row = 0;
            }
            let action = random.below(13);
            match action {
                // A new sign-in (after the password).
                0..=2 => {
                    let got = account.first_factor().await;
                    match model {
                        Some((a, _)) if a >= max => assert!(got.is_none(), "sign-in with a used-up row"),
                        Some((a, e)) => {
                            assert!(got.is_some());
                            model = Some((a, if reviewed { t + 300 } else { e }));
                        }
                        None => {
                            assert!(got.is_some());
                            model = Some((0, t + 300));
                            born = t;
                        }
                    }
                    if let Some(got) = got {
                        cookies.push(got.clone());
                        newest = Some(got);
                    }
                }
                // Wrong codes with the newest cookie, or an old one.
                3..=5 => {
                    let used = if action == 5 && !cookies.is_empty() {
                        Some(cookies[random.below(cookies.len() as u64) as usize].clone())
                    } else {
                        newest.clone()
                    };
                    if let Some(used) = used {
                        let answer = submit(app, &used, LOGIN).await;
                        assert!(session_of(&answer).is_none());
                        if Some(&used) == newest.as_ref() && model.is_some_and(|m| m.0 < max) {
                            model = model.map(|(a, e)| (a + 1, e));
                        }
                    }
                }
                // Wrong step-up codes.
                6..=7 => {
                    let status = disable(app, &session, STEP_UP).await;
                    match model {
                        Some((a, _)) if a >= step_up => assert_eq!(status, StatusCode::TOO_MANY_REQUESTS),
                        Some((a, e)) => {
                            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
                            model = Some((a + 1, e));
                        }
                        None => {
                            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
                            model = Some((1, t + 300));
                            born = t;
                        }
                    }
                }
                // A valid step-up that keeps the factor.
                8 => {
                    let valid = account.code().await;
                    let answer = super::verify_step_up(account.id, &valid).await;
                    match model {
                        Some((a, _)) if a >= step_up => assert_eq!(answer, Err(super::MfaError::TooManyAttempts)),
                        Some(_) => assert_eq!(answer, Ok(())),
                        None => {
                            assert_eq!(answer, Ok(()));
                            model = Some((0, t + 300));
                            born = t;
                        }
                    }
                }
                // A valid sign-in.
                9 => {
                    if let Some(used) = newest.clone() {
                        let valid = account.code().await;
                        let answer = submit(app, &used, &valid).await;
                        if model.is_some_and(|m| m.0 < max) {
                            // The epoch may have moved on: then no session, but the row ends.
                            if let Some(new) = session_of(&answer) {
                                session = new;
                            }
                            model = None;
                            newest = None;
                            worst_row = worst_row.max(in_row);
                            in_row = 0;
                            whole.push(('|', t));
                        } else {
                            assert!(session_of(&answer).is_none(), "a used-up row signed in");
                        }
                    }
                }
                // Turning it off with the right code, then on again.
                10 => {
                    let valid = account.code().await;
                    let status = disable(app, &session, &valid).await;
                    let limited = model.is_some_and(|m| m.0 >= step_up);
                    assert_eq!(account.enrolled().await, limited, "disable answered {status}");
                    if !limited {
                        model = None;
                        newest = None;
                        worst_row = worst_row.max(in_row);
                        in_row = 0;
                        whole.push(('|', t));
                    }
                    let setup = post(app, "/account/security/mfa/setup", &[&session], "").await.status();
                    assert_eq!(setup, if limited { StatusCode::CONFLICT } else { StatusCode::OK });
                    if !limited {
                        execute(&format!("UPDATE user_mfa_factors SET secret = '{}' WHERE user_id = {}", account.key, account.id)).await;
                        let valid = account.code().await;
                        let on = post(app, "/account/security/mfa/confirm", &[&session], &format!("code={valid}")).await;
                        session = session_of(&on).expect("confirm renews the session");
                    }
                }
                // Sign out everywhere, or the reset command and enrolling again.
                11 => {
                    if random.below(2) == 0 {
                        assert_eq!(post(app, "/logout/everywhere", &[&session], "").await.status(), StatusCode::SEE_OTHER);
                    } else {
                        super::admin::reset(&account.email).await.unwrap();
                        assert!(row(account.id).await.is_none());
                        account.enroll().await;
                        model = None;
                        newest = None;
                        worst_row = worst_row.max(in_row);
                        in_row = 0;
                        whole.push(('|', t));
                    }
                    session = account.session().await;
                }
                // A password change.
                _ => {
                    if random.below(3) == 0 {
                        let next = format!("another-password-{}", random.below(1_000_000));
                        let form = format!("current_password={}&password={next}&password_confirmation={next}", account.password);
                        let changed = post(app, "/password/change", &[&session], &form).await;
                        session = session_of(&changed).expect("the change renews the session");
                        account.password = next;
                    }
                }
            }
            let log = drain(account.id);
            in_row += wrong(&log);
            checked_codes += log.len();
            whole.extend(log.iter().filter(|e| e.1 != 'v').map(|e| (e.1, e.0)));
            let stored = row(account.id).await.filter(|r| r.1 > t);
            if stored != model {
                mismatches.push(format!("seed {seed} action {action}: row {stored:?}, model {model:?}"));
                model = stored;
            }
        }
        worst_row = worst_row.max(in_row);
        // Between two valid sign-ins of the owner.
        for part in whole.split(|e| e.0 == '|') {
            worst_span = worst_span.max(densest(&part.iter().map(|e| (e.1, e.0)).collect::<Vec<_>>()));
        }
    }
    println!("RESULT sequences: {operations} actions, {checked_codes} codes checked, most wrong codes in one row {worst_row}, in any 300 s without a valid sign-in {worst_span}, shortest life of a row {shortest} s, differences from the model {}", mismatches.len());
    for line in mismatches.iter().take(5) {
        println!("RESULT   {line}");
    }
    assert!(mismatches.is_empty() && worst_row <= 5);
}

/// Parallel sign-ins, sign-in codes, step-up codes and valid step-ups while
/// the clock runs from the start of a row to one second before its first
/// possible end; then the last second and the first of the next row.
async fn floods(app: &App) {
    let account = Arc::new(account(app, "flood").await);
    let session = account.session().await;
    let (mut rows, mut sessions, mut unavailable, mut spans) = (Vec::new(), Vec::new(), 0, Vec::new());
    let mut base = 1_950_000_000i64;
    for window in 0..std::env::var("WINDOWS").map_or(24, |v| v.parse().unwrap()) {
        base += 10_000;
        CLOCK.store(base, Ordering::SeqCst);
        let newest = Arc::new(Mutex::new(account.first_factor().await));
        let clients = (0..14).map(|client| {
            let (app, account, session, newest) = (app.clone(), account.clone(), session.clone(), newest.clone());
            rullst::runtime::spawn(async move {
                let mut unavailable = 0usize;
                let mut random = Lcg(window as u64 * 100 + client);
                for round in 0..15 {
                    // The clock only goes forward, up to base + 299.
                    CLOCK.fetch_max(base + (round * 20 + random.below(20) as i64).min(299), Ordering::SeqCst);
                    let status = match client {
                        0..=3 => {
                            if let Some(new) = account.first_factor().await {
                                *newest.lock().unwrap() = Some(new);
                            }
                            StatusCode::OK
                        }
                        4..=8 => {
                            let used = newest.lock().unwrap().clone();
                            match used {
                                Some(used) => submit(&app, &used, LOGIN).await.status(),
                                None => StatusCode::OK,
                            }
                        }
                        9..=12 => disable(&app, &session, STEP_UP).await,
                        // Valid step-ups on odd windows only: each gives its own attempt back.
                        _ if window % 2 == 1 => {
                            let valid = account.code().await;
                            match super::verify_step_up(account.id, &valid).await {
                                Err(super::MfaError::Unavailable) => StatusCode::SERVICE_UNAVAILABLE,
                                _ => StatusCode::OK,
                            }
                        }
                        _ => StatusCode::OK,
                    };
                    unavailable += usize::from(status == StatusCode::SERVICE_UNAVAILABLE);
                }
                unavailable
            })
        });
        for client in clients.collect::<Vec<_>>() {
            unavailable += client.await.unwrap();
        }
        let log = drain(account.id);
        rows.push(wrong(&log));
        sessions.push(steps(&log));
        // What is left of the row, then the next row at once.
        let mut log = log;
        if let Some((_, end)) = row(account.id).await {
            CLOCK.store(end - 1, Ordering::SeqCst);
            for _ in 0..3 {
                if let Some(new) = account.first_factor().await {
                    CLOCK.store(row(account.id).await.unwrap().1 - 1, Ordering::SeqCst);
                    submit(app, &new, LOGIN).await;
                }
            }
            CLOCK.store(row(account.id).await.unwrap().1, Ordering::SeqCst);
            for _ in 0..7 {
                if let Some(new) = account.first_factor().await {
                    submit(app, &new, LOGIN).await;
                }
            }
        }
        log.extend(drain(account.id));
        spans.push(densest(&log));
    }
    println!("RESULT floods: wrong codes checked in the first 300 s of each row {rows:?}, of them from sessions {sessions:?}, answers 503 {unavailable}; most in any 300 s over a row's end {spans:?}");
    assert!(rows.iter().all(|&n| n <= 5), "more than five");
}

/// Sessions flood the disable form while the owner signs in with the
/// password form, two typing errors and the right code; one window after the
/// other, without pause for the sessions.
async fn owner_and_sessions(app: &App) {
    let account = Arc::new(account(app, "owner").await);
    let (mut ok, mut out, mut answers) = (0, 0, Vec::new());
    let mut clock = 1_960_000_000i64;
    for window in 0..std::env::var("OWNER").map_or(10, |v| v.parse().unwrap()) {
        clock += [300, 301, 450, 17][window % 4];
        CLOCK.store(clock, Ordering::SeqCst);
        let stop = Arc::new(AtomicUsize::new(0));
        let mut clients = Vec::new();
        for _ in 0..8 {
            let (app, account, stop) = (app.clone(), account.clone(), stop.clone());
            let session = account.session().await;
            clients.push(rullst::runtime::spawn(async move {
                let mut refused = 0usize;
                while stop.load(Ordering::SeqCst) == 0 {
                    if disable(&app, &session, STEP_UP).await == StatusCode::TOO_MANY_REQUESTS {
                        refused += 1;
                    }
                }
                refused
            }));
        }
        if window % 2 == 0 {
            // The sessions come first.
            for _ in 0..400 {
                if row(account.id).await.is_some_and(|r| r.0 >= 2) { break; }
                rullst::runtime::time::sleep(std::time::Duration::from_millis(5)).await;
            }
            rullst::runtime::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        let first = account.login(app).await;
        let mut trail = vec![first.status().as_u16()];
        let mut signed_in = false;
        if let Some(cookie) = challenge(&first) {
            for code in [LOGIN, LOGIN] {
                trail.push(submit(app, &cookie, code).await.status().as_u16());
            }
            let valid = account.code().await;
            let passed = submit(app, &cookie, &valid).await;
            trail.push(passed.status().as_u16());
            signed_in = session_of(&passed).is_some();
        }
        stop.store(1, Ordering::SeqCst);
        for client in clients { client.await.unwrap(); }
        if signed_in { ok += 1 } else { out += 1; answers.push(trail) }
    }
    println!("RESULT owner with sessions flooding: signed in {ok}, kept out {out} {answers:?}");
    let wrong = drain(account.id);
    println!("RESULT owner with sessions flooding: step-up codes checked in all {}", steps(&wrong));
}

/// Someone with the password keeps signing in and sending codes; then the
/// owner resets the password by e-mail and signs in as soon as possible.
async fn owner_and_password(app: &App) {
    let mut account = account(app, "holder").await;
    let mut delays = Vec::new();
    let mut before = Vec::new();
    for run in 0..6i64 {
        let start = 1_970_000_000 + run * 100_000;
        CLOCK.store(start, Ordering::SeqCst);
        let mut held = Vec::new();
        // Twenty minutes of the other person's attempts; the owner tries each minute.
        let mut passed = 0;
        for minute in 0..20 {
            CLOCK.store(start + minute * 60 + run * 7, Ordering::SeqCst);
            for _ in 0..3 {
                if let Some(c) = challenge(&account.login(app).await) {
                    held.push(c.clone());
                    submit(app, &c, LOGIN).await;
                }
            }
            let mine = account.login(app).await;
            if let Some(c) = challenge(&mine) {
                // The other one signs in once more before the owner types.
                if minute % 2 == 0 { if let Some(c) = challenge(&account.login(app).await) { held.push(c); } }
                let valid = account.code().await;
                passed += usize::from(session_of(&submit(app, &c, &valid).await).is_some());
            }
        }
        before.push(passed);
        // One more waiting challenge of the other person, then the reset.
        if let Some(c) = challenge(&account.login(app).await) { held.push(c); }
        let t0 = now();
        execute(&format!("DELETE FROM password_reset_tokens WHERE user_id = {}", account.id)).await;
        let token = crate::models::password_reset::issue(account.id, crate::models::password_reset::unix_now()).await.unwrap().unwrap();
        let next = format!("reset-password-{run}-long");
        let form = format!("token={}&password={next}&password_confirmation={next}", token.expose());
        assert_eq!(post(app, "/password/reset", &[], &form).await.status(), StatusCode::SEE_OTHER);
        let old = std::mem::replace(&mut account.password, next);
        let mut delay = None;
        for second in 0..=900 {
            CLOCK.store(t0 + second, Ordering::SeqCst);
            // The old challenges and the old password go on being used.
            for c in held.iter().rev().take(2) { submit(app, c, LOGIN).await; }
            if second % 100 == 0 {
                let refused = post(app, "/login", &[], &format!("email={}&password={old}", account.email)).await;
                assert!(challenge(&refused).is_none());
            }
            if let Some(c) = account.first_factor().await {
                for h in held.iter().rev().take(5) { submit(app, h, LOGIN).await; }
                let valid = account.code().await;
                if session_of(&submit(app, &c, &valid).await).is_some() { delay = Some(second); break; }
            }
        }
        delays.push(delay);
    }
    drain(account.id);
    println!("RESULT someone with the password: owner's sign-ins that passed out of 20 in each run {before:?}; seconds from the password reset to the owner's sign-in {delays:?}");
}

/// "Sign out everywhere" from a session while the owner's code is awaited.
async fn everywhere(app: &App) {
    let account = account(app, "everywhere").await;
    CLOCK.store(1_980_000_000, Ordering::SeqCst);
    let (one, two) = (account.session().await, account.session().await);
    let waiting = challenge(&account.login(app).await).unwrap();
    let out = post(app, "/logout/everywhere", &[&one], "").await;
    assert_eq!(out.status(), StatusCode::SEE_OTHER);
    let valid = account.code().await;
    let refused = submit(app, &waiting, &valid).await;
    let first = (refused.status().as_u16(), session_of(&refused).is_some());
    let again = challenge(&account.login(app).await).unwrap();
    // The sessions that did it are gone: they cannot do it again.
    let mut repeated = Vec::new();
    for session in [&one, &two] {
        let answer = post(app, "/logout/everywhere", &[session], "").await;
        repeated.push(answer.headers()["location"].to_str().unwrap().to_owned());
        assert_ne!(disable(app, session, STEP_UP).await, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let valid = account.code().await;
    let passed = session_of(&submit(app, &again, &valid).await).is_some();
    drain(account.id);
    println!("RESULT sign out everywhere: the waiting code answered {first:?} (status, session), the same sessions then get {repeated:?}, the owner's next sign-in passes: {passed}");
    assert!(!first.1 && passed);
}

/// Requests without a session or the password never touch the account's row.
async fn outsiders(app: &App) {
    let account = account(app, "outside").await;
    CLOCK.store(1_990_000_000, Ordering::SeqCst);
    let forged = format!("rullst_mfa_challenge={}", "A".repeat(32));
    let mut statuses = Vec::new();
    let ended = account.session().await;
    post(app, "/logout", &[&ended], "").await;
    for _ in 0..8 {
        statuses.push(submit(app, &forged, STEP_UP).await.status().as_u16());
        statuses.push(submit(app, "a=b", STEP_UP).await.status().as_u16());
        for session in ["rullst_session=abc", ended.as_str(), "x=y"] {
            statuses.push(disable(app, session, STEP_UP).await.as_u16());
        }
        let bad = post(app, "/login", &[], &format!("email={}&password=not-the-password", account.email)).await;
        assert!(challenge(&bad).is_none());
        post(app, "/register", &[], &format!("name=Again&email={}&password={PASSWORD}", account.email)).await;
        post(app, "/password/forgot", &[], &format!("email={}", account.email)).await;
        post(app, "/password/reset", &[], &format!("token=abc&password={PASSWORD}&password_confirmation={PASSWORD}")).await;
    }
    statuses.sort_unstable();
    statuses.dedup();
    let touched = row(account.id).await;
    let codes = drain(account.id).len();
    let valid = account.code().await;
    let step_up = super::verify_step_up(account.id, &valid).await;
    drain(account.id);
    println!("RESULT without a session or the password: answers {statuses:?}, row {touched:?}, codes checked {codes}, a step-up then answers {step_up:?}");
    assert!(touched.is_none() && codes == 0 && step_up.is_ok());
}

/// At every count from the limit on, no protected action passes with the
/// right code, and the factor stays.
async fn limited_actions(app: &App, reviewed: bool) {
    let account = account(app, "limited").await;
    CLOCK.store(2_000_000_000, Ordering::SeqCst);
    let session = account.session().await;
    let mut seen = Vec::new();
    for attempts in 0..=6 {
        execute(&format!("DELETE FROM mfa_challenges WHERE user_id = {}", account.id)).await;
        account.first_factor().await.unwrap();
        execute(&format!("UPDATE mfa_challenges SET attempts = {attempts} WHERE user_id = {}", account.id)).await;
        let valid = account.code().await;
        let own = super::verify_step_up(account.id, &valid).await.is_ok();
        let valid = account.code().await;
        let status = disable(app, &session, &valid).await.as_u16();
        let on = account.enrolled().await;
        let setup = post(app, "/account/security/mfa/setup", &[&session], "").await.status().as_u16();
        let confirm = post(app, "/account/security/mfa/confirm", &[&session], &format!("code={valid}")).await.status().as_u16();
        if on {
            assert!(account.enrolled().await && setup == 409 && confirm == 422, "{setup} {confirm}");
        }
        seen.push((attempts, own, status, on));
        account.enroll().await;
    }
    drain(account.id);
    println!("RESULT limited actions (attempts, own step-up passes, disable, factor still on): {seen:?}");
    let limit = if reviewed { 2 } else { 5 };
    assert!(seen.iter().all(|s| (s.0 < limit) == s.1 && s.3 != (s.0 < limit)));
}

/// How long a step-up stays refused when someone signs in again and again
/// without sending codes.
async fn renewals(app: &App) {
    let account = account(app, "renewals").await;
    let start = 2_010_000_000;
    let mut seen = Vec::new();
    for attempts in [2, 4] {
        CLOCK.store(start + attempts * 100_000, Ordering::SeqCst);
        account.first_factor().await.unwrap();
        execute(&format!("UPDATE mfa_challenges SET attempts = {attempts} WHERE user_id = {}", account.id)).await;
        for _ in 0..6 {
            CLOCK.fetch_add(290, Ordering::SeqCst);
            let _ = challenge(&account.login(app).await);
        }
        seen.push((attempts, now() - start - attempts * 100_000, row(account.id).await.map(|r| (r.0, r.1 - now()))));
        let valid = account.code().await;
        println!("RESULT renewals: {attempts} attempts, a sign-in without a code every 290 s for {} s: row (attempts, seconds left) {:?}, a step-up with the right code answers {:?}", seen.last().unwrap().1, seen.last().unwrap().2, super::verify_step_up(account.id, &valid).await);
    }
    drain(account.id);
}

/// A sign-in that read the clock and then waited for the row, while another
/// one renewed it later.
async fn late_statement(app: &App) {
    let account = Arc::new(account(app, "late").await);
    let t = 2_020_000_000;
    CLOCK.store(t, Ordering::SeqCst);
    if Orm::driver().unwrap() == "sqlite" { return; }
    account.first_factor().await.unwrap();
    execute(&format!("UPDATE mfa_challenges SET attempts = 4 WHERE user_id = {}", account.id)).await;
    let mut other = Orm::pool().unwrap().begin().await.unwrap();
    let sql = format!("UPDATE mfa_challenges SET expires_at = {} WHERE user_id = {}", t + 40 + 300, account.id);
    sqlx::query(sqlx::AssertSqlSafe(sql.as_str())).execute(&mut *other).await.unwrap();
    let late = { let account = account.clone(); rullst::runtime::spawn(async move { account.first_factor().await.is_some() }) };
    rullst::runtime::time::sleep(std::time::Duration::from_millis(500)).await;
    CLOCK.store(t + 40, Ordering::SeqCst);
    other.commit().await.unwrap();
    let passed = late.await.unwrap();
    println!("RESULT late statement: a sign-in that waited 40 s for the row passed {passed}; the row had 300 s left and now has {:?}", row(account.id).await.map(|r| r.1 - now()));
}

/// The same late clock in the two statements that write an expiry: a sign-in
/// that read the clock before the row existed changes it (`replace`) or
/// writes it (`insert`) 40 s later.
async fn late_orders(app: &App) {
    if Orm::driver().unwrap() == "sqlite" { return; }
    for order in ["replace", "insert"] {
        let account = Arc::new(account(app, &format!("late{order}")).await);
        let t = 2_030_000_000;
        CLOCK.store(t, Ordering::SeqCst);
        // Another request's row, not visible yet: the late one waits for it.
        let mut other = Orm::pool().unwrap().begin().await.unwrap();
        let sql = format!("INSERT INTO mfa_challenges (user_id, id_hash, target, session_epoch, attempts, expires_at) VALUES ({}, '{order}', '/', 0, 4, {})", account.id, t + 40 + 300);
        sqlx::query(sqlx::AssertSqlSafe(sql.as_str())).execute(&mut *other).await.unwrap();
        let late = { let account = account.clone(); rullst::runtime::spawn(async move { account.first_factor().await.is_some() }) };
        rullst::runtime::time::sleep(std::time::Duration::from_millis(500)).await;
        CLOCK.store(t + 40, Ordering::SeqCst);
        if order == "replace" { other.commit().await.unwrap() } else { other.rollback().await.unwrap() }
        let passed = late.await.unwrap();
        println!("RESULT late {order}: passed {passed}; the row, 40 s after the late request read the clock: (attempts, seconds left) {:?}", row(account.id).await.map(|r| (r.0, r.1 - now())));
    }
}

/// Only sessions, in parallel: how many of their codes are checked in a row.
async fn sessions_only(app: &App) {
    let account = Arc::new(account(app, "sessionsonly").await);
    let session = account.session().await;
    let mut checked = Vec::new();
    for window in 0..15i64 {
        CLOCK.store(2_040_000_000 + window * 1_000, Ordering::SeqCst);
        let clients = (0..12).map(|_| {
            let (app, session) = (app.clone(), session.clone());
            rullst::runtime::spawn(async move { for _ in 0..10 { disable(&app, &session, STEP_UP).await; } })
        });
        for client in clients.collect::<Vec<_>>() { client.await.unwrap(); }
        checked.push(steps(&drain(account.id)));
    }
    println!("RESULT sessions only, 120 parallel codes in each row: checked {checked:?}");
}

async fn attempts(user: i32) -> Option<i32> {
    row(user).await.map(|r| r.0)
}

/// A valid step-up waits for the factor's row after its code was counted;
/// meanwhile its challenge ends or is renewed and a wrong code is counted.
/// Then it gives its attempt back, or not.
async fn refunds(app: &App) {
    if Orm::driver().unwrap() == "sqlite" { return; }
    // (what happens, the row is deleted, seconds until the next sign-in)
    let cases: [(&str, bool, i64); 5] = [
        ("a new row in the same second", true, 0),
        ("a new row one second later", true, 1),
        ("the same row, renewed in the same second", false, 0),
        ("the same row, renewed one second later", false, 1),
        ("the row ended by its own time, then a new one", false, -1),
    ];
    for (n, (name, delete, later)) in cases.into_iter().enumerate() {
        let account = Arc::new(account(app, &format!("refund{n}")).await);
        let t = 2_060_000_000 + n as i64 * 10_000;
        let mut before = 0;
        if later < 0 {
            // It has one second left when the step-up counts its code in it.
            CLOCK.store(t - 299, Ordering::SeqCst);
            account.first_factor().await.unwrap();
        } else if !delete {
            CLOCK.store(t, Ordering::SeqCst);
            account.first_factor().await.unwrap();
        }
        CLOCK.store(t, Ordering::SeqCst);
        let valid = account.code().await;
        let mut factor = Orm::pool().unwrap().begin().await.unwrap();
        let sql = format!("UPDATE user_mfa_factors SET last_accepted_step = 1 WHERE user_id = {}", account.id);
        sqlx::query(sqlx::AssertSqlSafe(sql.as_str())).execute(&mut *factor).await.unwrap();
        let step_up = { let account = account.clone(); rullst::runtime::spawn(async move { super::verify_step_up(account.id, &valid).await }) };
        for _ in 0..200 {
            if attempts(account.id).await == Some(1) { before = 1; break; }
            rullst::runtime::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(before, 1, "not counted");
        if delete { execute(&format!("DELETE FROM mfa_challenges WHERE user_id = {}", account.id)).await; }
        CLOCK.store(t + later.abs(), Ordering::SeqCst);
        let mut guesses = 0;
        let new = account.first_factor().await.unwrap();
        submit(app, &new, LOGIN).await;
        let held = attempts(account.id).await;
        factor.commit().await.unwrap();
        let answer = step_up.await.unwrap();
        let after = attempts(account.id).await;
        // How many codes the row still takes.
        while guesses < 20 {
            let n = wrong(&drain(account.id));
            guesses += n;
            submit(app, &new, LOGIN).await;
            if wrong(&CHECKED.lock().unwrap().iter().filter(|e| e.0 == account.id).map(|e| (e.1, e.2)).collect::<Vec<_>>()) == 0 { break; }
        }
        println!("RESULT refund, {name}: step-up {answer:?}, attempts {held:?} before and {after:?} after it, wrong codes checked in the row {guesses}");
        assert!(guesses <= 6);
    }
}

/// Valid step-ups while others sign in and, from a random moment on, send
/// wrong codes: the attempts given back never buy a sixth wrong code.
async fn refund_floods(app: &App) {
    let account = Arc::new(account(app, "refundflood").await);
    let (mut rows, mut passed, mut unavailable) = (Vec::new(), Vec::new(), 0);
    let mut random = Lcg(99);
    for window in 0..40i64 {
        let base = 2_070_000_000 + window * 10_000;
        CLOCK.store(base, Ordering::SeqCst);
        let newest = Arc::new(Mutex::new(account.first_factor().await));
        let (ok, stop) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let burst = random.below(25) as usize;
        let mut clients = Vec::new();
        for client in 0..9usize {
            let (app, account, newest) = (app.clone(), account.clone(), newest.clone());
            let (ok, stop) = (ok.clone(), stop.clone());
            clients.push(rullst::runtime::spawn(async move {
                let mut unavailable = 0usize;
                match client {
                    // Valid step-ups, one at a time (a replayed code counts as wrong).
                    0 => {
                        while ok.load(Ordering::SeqCst) < 60 {
                            let valid = account.code().await;
                            match super::verify_step_up(account.id, &valid).await {
                                Ok(()) => { ok.fetch_add(1, Ordering::SeqCst); }
                                Err(super::MfaError::Unavailable) => unavailable += 1,
                                Err(_) => break,
                            }
                        }
                        stop.store(1, Ordering::SeqCst);
                    }
                    // Sign-ins; on even windows the clock passes too.
                    1..=2 => while stop.load(Ordering::SeqCst) == 0 {
                        if window % 2 == 0 && now() < base + 290 { CLOCK.fetch_add(1, Ordering::SeqCst); }
                        if let Some(new) = account.first_factor().await { *newest.lock().unwrap() = Some(new); }
                        rullst::runtime::time::sleep(std::time::Duration::from_millis(1)).await;
                    },
                    _ => {
                        while stop.load(Ordering::SeqCst) == 0 && ok.load(Ordering::SeqCst) < burst {
                            rullst::runtime::time::sleep(std::time::Duration::from_micros(200)).await;
                        }
                        for _ in 0..4 {
                            let used = newest.lock().unwrap().clone();
                            if let Some(used) = used { submit(&app, &used, LOGIN).await; }
                        }
                    }
                }
                unavailable
            }));
        }
        for client in clients { unavailable += client.await.unwrap(); }
        // What the row still takes.
        for _ in 0..8 {
            if let Some(new) = account.first_factor().await { submit(app, &new, LOGIN).await; }
        }
        rows.push(wrong(&drain(account.id)));
        passed.push(ok.load(Ordering::SeqCst));
    }
    println!("RESULT refund floods: valid step-ups that passed in each row {passed:?}, wrong codes checked in each row {rows:?}, step-ups answered 503 {unavailable}");
    assert!(rows.iter().all(|&n| n <= 5), "more than five");
}

/// `remove_factor` (and the reset command) at the same moment as sign-ins,
/// wrong codes and step-ups of the same account and of its neighbours.
async fn removals(app: &App) {
    CLOCK.store(2_080_000_000, Ordering::SeqCst);
    let mut accounts = Vec::new();
    for n in 0..4 { accounts.push(Arc::new(account(app, &format!("removed{n}")).await)); }
    let stop = Arc::new(AtomicUsize::new(0));
    let (failed_sign_ins, failed_step_ups, orphans) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (mut others, mut removers) = (Vec::new(), Vec::new());
    for account in &accounts {
        for client in 0..5 {
            let (app, account, stop) = (app.clone(), account.clone(), stop.clone());
            let (sign_ins, step_ups) = (failed_sign_ins.clone(), failed_step_ups.clone());
            others.push(rullst::runtime::spawn(async move {
                while stop.load(Ordering::SeqCst) == 0 {
                    if client < 3 {
                        match super::second_step_at(account.id, 0, "/dashboard").await {
                            Ok(Some(response)) => {
                                let new = challenge(&response).unwrap();
                                if submit(&app, &new, LOGIN).await.status() == StatusCode::SERVICE_UNAVAILABLE { sign_ins.fetch_add(1, Ordering::SeqCst); }
                            }
                            Err(super::MfaError::Unavailable) => { sign_ins.fetch_add(1, Ordering::SeqCst); }
                            _ => {}
                        }
                    } else if super::verify_step_up(account.id, STEP_UP).await == Err(super::MfaError::Unavailable) {
                        step_ups.fetch_add(1, Ordering::SeqCst);
                    }
                    rullst::runtime::time::sleep(std::time::Duration::from_millis(1)).await;
                }
            }));
        }
        let (account, orphans) = (account.clone(), orphans.clone());
        removers.push(rullst::runtime::spawn(async move {
            let (mut failed, mut most, mut half) = (0, 0, 0);
            for round in 0..60 {
                let removed = if round % 2 == 0 { super::remove_factor(account.id).await.is_ok() } else { super::admin::reset(&account.email).await.is_ok() };
                failed += usize::from(!removed);
                half += usize::from(removed && account.enrolled().await);
                rullst::runtime::time::sleep(std::time::Duration::from_millis(3)).await;
                // Rows that a request in flight wrote after the removal.
                orphans.fetch_add(usize::from(row(account.id).await.is_some()), Ordering::SeqCst);
                drain(account.id);
                for _ in 0..5 {
                    let sql = format!("INSERT INTO user_mfa_factors (user_id, secret, confirmed) VALUES ({}, '{}', 1)", account.id, account.key);
                    if sqlx::query(sqlx::AssertSqlSafe(sql.as_str())).execute(Orm::pool().unwrap()).await.is_ok() || account.enrolled().await { break; }
                }
                rullst::runtime::time::sleep(std::time::Duration::from_millis(15)).await;
                most = most.max(wrong(&drain(account.id)));
            }
            (failed, most, half)
        }));
    }
    let mut seen = Vec::new();
    for remover in removers { seen.push(remover.await.unwrap()); }
    stop.store(1, Ordering::SeqCst);
    for other in others { other.await.unwrap(); }
    println!("RESULT removals: 60 for each of 4 accounts (failed, most wrong codes checked against one factor, still enrolled) {seen:?}; sign-ins answered 503 {}, step-ups {}; a row written after the removal by a request in flight {}", failed_sign_ins.load(Ordering::SeqCst), failed_step_ups.load(Ordering::SeqCst), orphans.load(Ordering::SeqCst));
}

/// The two changed answers, for someone without the password.
async fn messages(app: &App) {
    fn plain(mut body: String, account: &Account) -> String {
        body = body.replace(&account.email, "EMAIL").replace(&account.email.replace('@', "%40"), "EMAIL");
        for name in ["nonce=\"", "name=\"_token\" value=\""] {
            let mut out = String::new();
            let mut rest = body.as_str();
            while let Some(at) = rest.find(name) {
                out.push_str(&rest[..at + name.len()]);
                rest = &rest[at + name.len()..];
                rest = &rest[rest.find('"').unwrap()..];
            }
            out.push_str(rest);
            body = out;
        }
        body
    }
    CLOCK.store(2_090_000_000, Ordering::SeqCst);
    let used_up = account(app, "messageused").await;
    let fresh = account(app, "messagefresh").await;
    let none = Account { id: 0, email: "messagenone@example.test".to_owned(), password: String::new(), key: String::new() };
    used_up.first_factor().await.unwrap();
    execute(&format!("UPDATE mfa_challenges SET attempts = 5 WHERE user_id = {}", used_up.id)).await;
    let mut seen = Vec::new();
    for account in [&used_up, &fresh, &none] {
        let answer = post(app, "/login", &[], &format!("email={}&password=not-the-password", account.email)).await;
        seen.push((answer.status().as_u16(), challenge(&answer).is_some(), plain(text(answer).await, account)));
    }
    println!("RESULT messages: wrong password, account with used-up codes, without, no account: statuses {:?}, same page {}", seen.iter().map(|s| s.0).collect::<Vec<_>>(), seen.iter().all(|s| *s == seen[0]));
    // Forged challenge ids while the account's codes are used up or not.
    let forged = submit(app, &format!("rullst_mfa_challenge={}", "B".repeat(32)), LOGIN).await;
    println!("RESULT messages: forged challenge {}, expired text {}", forged.status(), text(forged).await.contains("This sign-in expired"));
    // From a session: the same page whoever used the codes, and how many.
    let session = fresh.session().await;
    let mut pages = Vec::new();
    for attempts in [2, 3, 5] {
        execute(&format!("DELETE FROM mfa_challenges WHERE user_id = {}", fresh.id)).await;
        fresh.first_factor().await.unwrap();
        execute(&format!("UPDATE mfa_challenges SET attempts = {attempts} WHERE user_id = {}", fresh.id)).await;
        let answer = post(app, "/account/security/mfa/disable", &[&session], &format!("code={STEP_UP}")).await;
        pages.push((answer.status().as_u16(), plain(text(answer).await, &fresh)));
    }
    println!("RESULT messages: from a session at 2, 3, 5 attempts: statuses {:?}, same page {}", pages.iter().map(|p| p.0).collect::<Vec<_>>(), pages.iter().all(|p| *p == pages[0]));
    // With the password: replaced, used up.
    execute(&format!("DELETE FROM mfa_challenges WHERE user_id = {}", fresh.id)).await;
    let (old, new) = (fresh.first_factor().await.unwrap(), fresh.first_factor().await.unwrap());
    let replaced = submit(app, &old, LOGIN).await.status().as_u16();
    execute(&format!("UPDATE mfa_challenges SET attempts = 5 WHERE user_id = {}", fresh.id)).await;
    let full = submit(app, &new, LOGIN).await;
    let status = full.status().as_u16();
    println!("RESULT messages: holder of a challenge: replaced {replaced}, used up {status} with the text {}", text(full).await.contains("sign in again with a code"));
    // The advice: signing in with a code makes the step-up work again.
    execute(&format!("UPDATE mfa_challenges SET attempts = 3 WHERE user_id = {}", fresh.id)).await;
    let valid = fresh.code().await;
    let refused = super::verify_step_up(fresh.id, &valid).await;
    let new = fresh.first_factor().await.unwrap();
    let valid = fresh.code().await;
    let passed = session_of(&submit(app, &new, &valid).await).is_some();
    let valid = fresh.code().await;
    println!("RESULT messages: the advice: step-up {refused:?}, sign-in with a code {passed}, step-up then {:?}", super::verify_step_up(fresh.id, &valid).await);
    drain(fresh.id); drain(used_up.id);
    assert!(seen.iter().all(|s| *s == seen[0]) && pages.iter().all(|p| *p == pages[0]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn review_probe() {
    if let Ok(config) = std::fs::read_to_string("Rullst.toml") {
        let config = rullst::config::RullstConfig::from_toml(&config).unwrap();
        assert!(rullst::config::RullstConfig::set_global(config).is_ok());
    }
    let url = std::env::var("PROBE_DATABASE_URL").unwrap();
    Orm::init(&url).await.unwrap();
    for migration in crate::migrations::get_migrations() {
        migration.up().await.unwrap();
    }
    CLOCK.store(1_800_000_000, Ordering::SeqCst);
    let app = rullst::security::apply_security_baseline(
        crate::router().unwrap().into_axum(),
        rullst::config::RullstConfig::global().security.clone(),
        rullst::config::Environment::Test,
    )
    .unwrap();
    let app = &app;
    let reviewed = std::env::var("VARIANT").unwrap() != "candidate";
    let only = std::env::var("ONLY").unwrap_or_default();
    let wanted = |name: &str| only.is_empty() || only.split(',').any(|o| o == name);
    println!("RESULT ---- {} on {}", std::env::var("VARIANT").unwrap(), Orm::driver().unwrap());
    if wanted("sequences") { sequences(app, reviewed).await; }
    if wanted("floods") { floods(app).await; }
    if wanted("owner") { owner_and_sessions(app).await; }
    if wanted("password") { owner_and_password(app).await; }
    if wanted("everywhere") { everywhere(app).await; }
    if wanted("outsiders") { outsiders(app).await; }
    if wanted("limited") { limited_actions(app, reviewed).await; }
    if wanted("renewals") { renewals(app).await; }
    if wanted("late") { late_statement(app).await; }
    if wanted("late") { late_orders(app).await; }
    if wanted("sessions") { sessions_only(app).await; }
    if wanted("refunds") { refunds(app).await; }
    if wanted("refundfloods") { refund_floods(app).await; }
    if wanted("removals") { removals(app).await; }
    if wanted("messages") { messages(app).await; }
}
