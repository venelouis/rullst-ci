#!/usr/bin/env python3
"""Second look: the rules, the guide's steps on ac882187 and 13.0.0 projects, the contract."""
import json, os, pathlib, re, shutil, subprocess, sys, tempfile, textwrap
ROOT = pathlib.Path(__file__).resolve().parent.parent
W = pathlib.Path(tempfile.mkdtemp(prefix="review310b-"))
BASE = dict(os.environ, RULLST_DISABLE_UPDATE_CHECK="1", CARGO_TARGET_DIR=str(ROOT / "target"), CARGO_PROFILE_DEV_DEBUG="0",
            APP_KEY="0123456789abcdef" * 4, RULLST_ENV="development", BILLING_API_KEY="mock_contract",
            BILLING_WEBHOOK_SECRET="mock_contract", BILLING_PROVIDER="stripe")
BASE.pop("DATABASE_URL", None)
def sh(cmd, cwd, env=BASE, check=True, keep=80):
    print("$", " ".join(map(str, cmd)), flush=True)
    r = subprocess.run(cmd, cwd=cwd, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if r.returncode and check:
        print("\n".join(r.stdout.splitlines()[-keep:])); raise SystemExit(f"failed: {cmd}")
    return r
def cli(name, binary):
    d = W / f"bin-{name}"; d.mkdir(); shutil.copy(binary, d / "cargo-rullst")
    return dict(BASE, PATH=f"{d}:{os.environ['PATH']}")
sh(["cargo", "build", "-p", "cargo-rullst", "--bins"], ROOT)
NEW = cli("new", ROOT / "target/debug/cargo-rullst")
rc2 = W / "rc2"; sh(["git", "worktree", "add", "--detach", str(rc2), "ac882187"], ROOT)
sh(["cargo", "build", "-p", "cargo-rullst", "--bins"], rc2, dict(BASE, CARGO_TARGET_DIR=str(W / "t-rc2")))
RC2 = cli("rc2", W / "t-rc2/debug/cargo-rullst"); shutil.rmtree(W / "t-rc2")
sh(["cargo", "install", "cargo-rullst", "--version", "13.0.0", "--locked", "--root", str(W / "i13")], ROOT, dict(BASE, CARGO_TARGET_DIR=str(W / "t-13")))
OLD = cli("13.0.0", W / "i13/bin/cargo-rullst"); shutil.rmtree(W / "t-13")
CODES = {"V13-MFA-ATTEMPT-LIMIT": "ATTEMPT-LIMIT", "V13-MFA-STEP-UP-SHARE": "STEP-UP-SHARE", "V13-PASSWORD-RESET-COOLDOWN": "RESET-COOLDOWN"}
def rules(app, label, extra=()):
    r = subprocess.run(["cargo", "rullst", "upgrade", "--dry-run", "--json", *extra], cwd=app, env=NEW, text=True, capture_output=True)
    plan = json.loads(r.stdout)
    print("RESULT rules", label, "->", [(CODES[f["code"]], f.get("line")) for f in plan["source_findings"] if f["code"] in CODES] or "silent", flush=True)
def one(text, a, b, n=1):
    assert text.count(a) == n, (a, text.count(a)); return text.replace(a, b)
def saas(env, name, cwd):
    app = W / name
    sh(["cargo", "rullst", "new", str(app), "--default", "--blueprint", "saas", "--database", "sqlite", "--skip-initial-migration"], cwd, env)
    return app
def dev(app):
    m = app / "Cargo.toml"; t = m.read_text()
    m.write_text(t.replace("[dev-dependencies]\n", '[dev-dependencies]\ntower = { version = "0.5", features = ["util"] }\n', 1) if "[dev-dependencies]" in t else t + '\n[dev-dependencies]\ntower = { version = "0.5", features = ["util"] }\n')
def point(app):
    m = app / "Cargo.toml"; t = m.read_text().replace(str(rc2), str(ROOT))
    if "13.0.0" in t: t = re.sub(r'"=?13\.0\.0"', '"=13.1.0-rc.2"', t)
    crates = sorted(p.parent.name for p in ROOT.glob("rullst*/Cargo.toml"))
    if str(ROOT) not in t: t += "\n[patch.crates-io]\n" + "".join(f'{c} = {{ path = "{ROOT}/{c}" }}\n' for c in crates)
    m.write_text(t); shutil.copy(ROOT / "Cargo.lock", app / "Cargo.lock")
def results(r):
    lines = r.stdout.splitlines()
    print("\n".join(l for l in lines if "RESULT" in l or "panicked" in l or l.startswith("error") or "test result" in l), flush=True)
    if r.returncode:
        at = next((i for i, l in enumerate(lines) if "panicked" in l or l.startswith("error")), 0)
        print("---- tail\n" + "\n".join(lines[max(0, at-3):at+60]), flush=True)
CH = "src/controllers/mfa/challenge.rs"; ACC = "src/controllers/mfa/account.rs"
GUIDE = (ROOT / "docs/src/migration-v13.md").read_text()
item = GUIDE.split("- **Two-step verification made by the CLI of 13.1.0-rc.2")[1].split("\n- **")[0]
flat = " ".join(item.split())
FUNCTION = textwrap.dedent(item.split("```rust,ignore\n")[1].split("```")[0])
SET = re.search(r"`(SET id_hash = .*?) WHERE …`", flat).group(1)
ASSERT = re.search(r"`(const _: \(\) = .*?;)`", flat).group(1)
REFUND = re.search(r"`(WHERE user_id = \? AND attempts > 0 AND .*?)`", flat).group(1)
print("RESULT from the guide:", SET, "|", ASSERT, "|", REFUND)
def function(text, name):
    a = text.index(f"pub(super) async fn {name}("); return text[a:text.index("\n}\n", a) + 3]

# The guide's steps on challenge.rs, as an application's author does them.
def step1(t):
    t = one(t, "pub const MAX_ATTEMPTS: i32 = 5;", "pub const MAX_ATTEMPTS: i32 = 5;\npub const STEP_UP_ATTEMPTS: i32 = 2;\n" + ASSERT)
    head, tail = t.split("async fn count_step_up(")
    return head + "async fn count_step_up(" + one(tail, ".bind(MAX_ATTEMPTS)", ".bind(STEP_UP_ATTEMPTS)")
def step2(t):
    t = one(t, "SET id_hash = ?, target = ?, session_epoch = ? WHERE", SET + " WHERE")
    at = t.index("async fn replace(")
    return t[:at] + t[at:].replace(".bind(issue.epoch)", ".bind(issue.epoch)" + "\n            .bind(now.saturating_add(CHALLENGE_SECONDS))" * 2, 1)
def step3(t):
    t = one(t, "async fn count_step_up(owner: i64) -> Result<bool, MfaError> {", "async fn count_step_up(owner: i64, now: i64) -> Result<bool, MfaError> {")
    head, tail = t.split("async fn count_step_up(")
    tail = tail.replace("    let now = unix_now();\n", "", 1)
    t = head + "async fn count_step_up(" + one(tail, "    if !count_step_up(owner).await? {", "    let now = unix_now();\n    if !count_step_up(owner, now).await? {")
    t = one(t, "SET attempts = attempts - 1 WHERE user_id = ? AND attempts > 0\"", "SET attempts = attempts - 1 " + REFUND + '"')
    at = t.index("SET attempts = attempts - 1")
    return t[:at] + one(t[at:].split("\n}\n", 1)[0], ".bind(owner)", ".bind(owner)\n            .bind(now.saturating_add(CHALLENGE_SECONDS))") + "\n}\n" + t[at:].split("\n}\n", 1)[1]
FAC, CON = "src/controllers/mfa/factor.rs", "src/controllers/mfa.rs"
def braces(text, start, indent=""):
    a = text.index(start); a = text.rindex("\n", 0, a) + 1; depth = 0
    for i in range(text.index(start), len(text)):
        depth += (text[i] == "{") - (text[i] == "}")
        if depth == 0 and text[i] == "}": return text[a:i+1]
def step4(app):
    p = app / FAC; t, n = p.read_text(), (fresh / FAC).read_text()
    t = one(t, braces(t, "pub async fn remove_factor("), braces(n, "pub async fn remove_factor("))
    old = [l for l in t.splitlines(True) if "Self::TooManyAttempts =>" in l]; assert len(old) == 1 and old[0].rstrip().endswith(","), old
    p.write_text(one(t, old[0], braces(n, "Self::TooManyAttempts =>") + "\n"))
def arm(text):
    at = text.index("match challenge::count_attempt("); return braces(text[at:], "Ok(false) => {")
def step5(app):
    p = app / CON; t = p.read_text(); at = t.index("match challenge::count_attempt(")
    p.write_text(t[:at] + one(t[at:].split("\n}\n", 1)[0], arm(t), arm((fresh / CON).read_text())) + "\n}\n" + t[at:].split("\n}\n", 1)[1])
code_only = lambda t: re.sub(r"\s+", "", "\n".join(l for l in re.split(r"#\[cfg\(test\)\]\nmod \w+", t)[0].splitlines() if not l.strip().startswith("//")))
plain = lambda t: code_only(t).replace("letexpires_at=now.saturating_add(CHALLENGE_SECONDS);", "").replace(".bind(expires_at)", ".bind(now.saturating_add(CHALLENGE_SECONDS))")
def same(app, files, label):
    print(f"RESULT {label}: equals the new project but for comments and one local name:", {f: plain((app / f).read_text()) == plain((fresh / f).read_text()) for f in files})
def clocked(app):
    p = app / CH; p.write_text(one(p.read_text(), "fn unix_now() -> i64 {\n", "fn unix_now() -> i64 {\n    #[cfg(test)]\n    return super::probe::now();\n    #[cfg(not(test))]\n"))
    f = app / FAC; sig = "pub async fn verify_second_factor(user_id: i32, code: &str) -> Result<(), MfaError> {\n"
    f.write_text(one(f.read_text(), sig, sig + "    #[cfg(test)]\n    super::probe::checked(user_id, code);\n"))
    shutil.copy(ROOT / "review310/probe.rs", app / "src/controllers/mfa/probe.rs")
    with (app / CON).open("a") as c: c.write("\n#[cfg(test)]\nmod probe;\n")
    dev(app)
def dev_once(app):
    if "tower = { version" not in (app / "Cargo.toml").read_text().split("[dev-dependencies]")[-1]: dev(app)
MOCK = dict(GOOGLE_CLIENT_ID="mock_google_client", GOOGLE_CLIENT_SECRET="mock_google_secret")
def lint(app, label):
    r = sh(["cargo", "clippy", "--all-targets", "--", "-D", "warnings"], app, check=False); print(f"RESULT {label}: clippy", r.returncode)
    if r.returncode: print("\n".join(r.stdout.splitlines()[-60:]))
    print(f"RESULT {label}: fmt", subprocess.run(["cargo", "fmt", "--check"], cwd=app, env=BASE, capture_output=True).returncode)
def flows(app, label):
    """The branch's own flow and race contracts, then the probe, in the hand-changed project."""
    for f in ("flow", "race"): shutil.copy(ROOT / f"cargo-rullst/tests/fixtures/mfa_{f}_contract.rs", app / f"src/controllers/mfa/{f}_contract.rs")
    with (app / CON).open("a") as c: c.write("\n#[cfg(test)]\nmod flow_contract;\n#[cfg(test)]\nmod race_contract;\n")
    dev_once(app)
    for f in ("flow", "race"):
        env = dict(BASE, **MOCK)
        if f == "race": env["DATABASE_URL"] = f"sqlite://{app}/race.db?mode=rwc"
        r = sh(["cargo", "test", "--features", "oauth-mock", f"generated_mfa_{f}_contract", "--", "--nocapture", "--test-threads=1"], app, env, check=False)
        print(f"RESULT {label}: the branch's {f} contract: exit", r.returncode); results(r)
def probed(app, label):
    clocked(app); url = f"sqlite://{app}/probe.db?mode=rwc"
    print(f"RESULT {label}: the probe")
    results(sh(["cargo", "test", "review_probe", "--", "--nocapture", "--test-threads=1"], app, dict(BASE, PROBE_DATABASE_URL=url, DATABASE_URL=url, VARIANT="reviewed", ONLY="sequences,floods,limited,refunds,removals,messages", SEQUENCES="20", WINDOWS="8"), check=False))
def oauth(app, env): sh(["cargo", "rullst", "make:oauth", "google"], app, env)
# --- new project
fresh = saas(NEW, "fresh", ROOT); sh(["cargo", "rullst", "make:mfa"], fresh, NEW); rules(fresh, "new project")
print("RESULT fmt of the new project", subprocess.run(["cargo", "fmt", "--check"], cwd=fresh, env=NEW, capture_output=True).returncode)
# --- ac882187 project: the rule after each step, then the whole guide
rc = saas(RC2, "rc", rc2); sh(["cargo", "rullst", "make:mfa"], rc, RC2); oauth(rc, RC2)
original = (rc / CH).read_text()
def variant(label, text): (rc / CH).write_text(text); rules(rc, f"rc.2 file, {label}")
variant("untouched", original)
variant("step 1", step1(original)); variant("step 2", step2(original)); variant("step 3", step3(original))
variant("steps 1 and 2", step2(step1(original))); variant("steps 1 and 3", step3(step1(original))); variant("steps 2 and 3", step3(step2(original)))
three = step3(step2(step1(original))); two = step2(step1(original)); variant("steps 1 to 3", three)
refund = "WHERE user_id = ? AND attempts > 0"
variant("steps 1 and 2, refund wrapped by a line break", one(two, refund, "WHERE user_id = ?\n         AND attempts > 0"))
variant("steps 1 and 2, refund wrapped by a backslash", one(two, refund, "WHERE user_id = ? \\\n         AND attempts > 0"))
variant("steps 1 and 2, refund in a raw string", one(two, '"UPDATE mfa_challenges SET attempts = attempts - 1 ' + refund + '"', 'r#"UPDATE mfa_challenges SET attempts = attempts - 1 ' + refund + '"#'))
variant("steps 1 and 2, refund's closing quote on the next line", one(two, refund + '"', refund + '\n        "'))
variant("steps 1 to 3, the old refund in comments", three + "\n/// SET attempts = attempts - 1 " + refund + "\"\n// \"SET attempts = attempts - 1 " + refund + "\"\nfn documented() {}\n")
(rc / CH).write_text(three)
whole = W / "whole"; shutil.copytree(rc, whole)
step4(rc); step5(rc); rules(rc, "rc.2 project after steps 1 to 5")
same(rc, (CH, FAC, CON), "rc.2 project by hand")
point(rc); lint(rc, "rc.2 project by hand")
keep = W / "rc-probe"; shutil.copytree(rc, keep)
if os.environ.get("PROBE_ONLY"): probed(keep, "rc.2 project by hand"); sys.exit(0)
flows(rc, "rc.2 project by hand"); probed(keep, "rc.2 project by hand")
# the other way of the guide: the whole new challenge.rs, then steps 4 and 5
shutil.copy(fresh / CH, whole / CH); step4(whole); step5(whole); rules(whole, "rc.2 project, challenge.rs replaced, steps 4 and 5"); point(whole); lint(whole, "rc.2 project, challenge.rs replaced, steps 4 and 5"); flows(whole, "rc.2 project, challenge.rs replaced, steps 4 and 5")
# --- 13.0.0 project: the older item, whose step 3 now copies the Ok(false) arm too
old = saas(OLD, "old", W); sh(["cargo", "rullst", "make:mfa"], old, OLD); oauth(old, OLD); rules(old, "13.0.0 project untouched")
for f in ("challenge.rs", "factor.rs", "account.rs"): shutil.copy(fresh / "src/controllers/mfa" / f, old / "src/controllers/mfa" / f)
def block(text, call): return braces(text, "match " + call)
c = old / CON; t = c.read_text(); n = (fresh / CON).read_text()
t = one(t, "pub use challenge::second_step;\n", "pub use challenge::second_step;\npub use challenge::second_step_at;\npub use challenge::verify_step_up;\n")
t = one(t, "let removed = match verify_second_factor(user_id, &form.code).await {", "let removed = match verify_step_up(user_id, &form.code).await {")
t = one(t, block(t, "account::sign_in_cookie(user_id, "), block(n, "account::sign_in_cookie(user_id, "))
t = one(t, block(t, "account::sign_in_cookie(challenge.account_id, "), "    let epoch = Some(challenge.epoch);\n" + block(n, "account::sign_in_cookie(challenge.account_id, "))
c.write_text(t); step5(old)
a = old / "src/controllers/auth_controller.rs"; a.write_text(one(a.read_text(), 'mfa::second_step(user.id, "/dashboard")', 'mfa::second_step_at(user.id, user.session_epoch, "/dashboard")'))
o = old / "src/controllers/oauth/mod.rs"; o.write_text(one(o.read_text(), "mfa::second_step(user.id, next)", "mfa::second_step_at(user.id, user.session_epoch, next)"))
mig = next((old / "src/migrations").glob("m*_create_user_mfa_factors_table.rs")); mig.write_text(re.sub(r"(expires_at BIGINT NOT NULL)\)", r"\1, session_epoch BIGINT NOT NULL DEFAULT 0)", mig.read_text()))
rules(old, "13.0.0 project after the older item", ("--from", "13.0.0")); same(old, (CH, FAC, CON), "13.0.0 project after the older item")
point(old); flows(old, "13.0.0 project after the older item")
# --- the ac882187 contract project
HOOKED = {}
def contract(key, env, cwd, ref_rev):
    app = saas(env, f"contract-{key}", cwd)
    (app / "src/models/user.rs").rename(app / "src/models/account.rs")
    for p in (app / "src").rglob("*.rs"):
        s = p.read_text(); m = s.replace("models::user::", "models::account::").replace("pub mod user;", "pub mod account;")
        if m != s: p.write_text(m)
    ref = subprocess.check_output(["git", "show", ref_rev + ":cargo-rullst/src/generators/auth_contract/reference.rs.template"], cwd=ROOT, text=True) if ref_rev else (ROOT / "cargo-rullst/src/generators/auth_contract/reference.rs.template").read_text()
    (app / "src/auth_contract.rs").write_text(ref.replace("crate::models::user::User", "crate::models::account::User"))
    for p in ("src/lib.rs", "src/main.rs"):
        if (app / p).exists() and "pub mod migrations;" in (app / p).read_text():
            (app / p).write_text((app / p).read_text().replace("pub mod migrations;", "pub mod auth_contract;\npub mod migrations;", 1)); break
    sh(["cargo", "rullst", "make:mfa"], app, env)
    return app
def add_epoch(app):
    con = app / "src/auth_contract.rs"
    con.write_text(one(one(con.read_text(), "    pub id: i32,\n", "    pub id: i32,\n    pub session_epoch: i64,\n"), "            id: user.id,\n", "            id: user.id,\n            session_epoch: user.session_epoch,\n"))
    acc = app / ACC; acc.write_text(one(acc.read_text(), "epoch: 0,", "epoch: account.session_epoch,"))
def hooked(app, sessions):
    """The contract with a call of the harness at each point; `sessions`: the reference's cookie with the epoch, or rows in a table."""
    con = app / "src/auth_contract.rs"; t = HOOKED.setdefault(app, con.read_text())
    call = lambda n: f"    #[cfg(test)]\n    crate::controllers::mfa::contract_points::at({n}).await;\n"
    f = function(t.replace("pub async fn sign_in_cookie(", "pub(super) async fn sign_in_cookie("), "sign_in_cookie").replace("pub(super) ", "pub ")
    head, body = f.split("{\n", 1)
    if sessions == "cookie":
        g = head + "{\n" + call(1) + body.replace("    let epoch = user", call(2) + "    let epoch = user", 1)
        g = g.replace("    rullst::auth::make_login_cookie_with_epoch(", "    let made = rullst::auth::make_login_cookie_with_epoch(", 1)
        g = g[:g.rindex("    )\n}")] + "    );\n" + call(3) + "    made\n}\n"
        change = 'User::revoke_sessions(1).await.unwrap()'
        t2 = t + f"\n#[cfg(test)]\npub async fn change(half: usize) {{\n    if half == 0 {{ {change} }}\n}}\n"
    else:
        g = head + "{\n" + call(1) + '''    let user = User::find(id).await.map_err(|error| rullst::auth::AuthError::General(error.to_string()))?.ok_or(rullst::auth::AuthError::SessionRevoked)?;
''' + call(2) + '''    let token = rullst::security::runtime::generate_mfa_secret();
    rullst::db::sqlx::query("INSERT INTO own_sessions (token, user_id) VALUES (?, ?)").bind(token.as_str()).bind(i64::from(user.id)).execute(rullst::db::Orm::pool().unwrap()).await.unwrap();
''' + call(3) + '''    Ok(format!("rullst_session={token}; Path=/; HttpOnly"))
}
'''
        order = {"rows, number first": (0, 1), "rows, number last": (1, 0)}[sessions]
        t2 = t + f'''
#[cfg(test)]
pub async fn change(half: usize) {{
    let sql = if half == {order[0]} {{ "UPDATE users SET session_epoch = session_epoch + 1 WHERE id = 1" }} else {{ "DELETE FROM own_sessions WHERE user_id = 1" }};
    rullst::db::sqlx::query(sql).execute(rullst::db::Orm::pool().unwrap()).await.unwrap();
}}
'''
        r = t2.index("pub async fn require_account("); e = t2.index("\n}\n", r) + 3
        t2 = t2[:r] + '''pub async fn require_account(mut request: Request, next: Next) -> Response {
    let token = request.headers().get("cookie").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("rullst_session=")).unwrap_or_default().to_owned();
    let row: Option<(i64,)> = rullst::db::sqlx::query_as("SELECT user_id FROM own_sessions WHERE token = ?").bind(token).fetch_optional(rullst::db::Orm::pool().unwrap()).await.unwrap();
    match row {
        Some((id,)) => { request.extensions_mut().insert(id as i32); next.run(request).await }
        None => Redirect::to("/login").into_response(),
    }
}
''' + t2[e:]
    t2 = one(t2, f, g)
    old = "    Ok(User::find(id).await?.map(ContractAccount::from))\n"
    t2 = one(t2, old, call(4) + "    let found = User::find(id).await?.map(ContractAccount::from);\n" + call(5) + "    Ok(found)\n")
    con.write_text(t2)
def install(app):
    shutil.copy(ROOT / "review310/contract_points.rs", app / "src/controllers/mfa/contract_points.rs")
    with (app / "src/controllers/mfa.rs").open("a") as c: c.write("\n#[cfg(test)]\npub(crate) mod contract_points;\n")
    dev(app); point(app)
def points(app, label):
    results(sh(["cargo", "test", "contract_points", "--", "--nocapture"], app, dict(BASE, CASE=label), check=False))

rcc = contract("rc2", RC2, rc2, "ac882187"); rules(rcc, "rc.2 contract project untouched")
(rcc / CH).write_text(step3(step2(step1((rcc / CH).read_text())))); step4(rcc); step5(rcc)
add_epoch(rcc); t = (rcc / ACC).read_text(); (rcc / ACC).write_text(one(t, function(t, "sign_in_cookie"), FUNCTION))
rules(rcc, "rc.2 contract project after the guide"); point(rcc); lint(rcc, "rc.2 contract project after the guide"); install(rcc)
for kind in ("cookie", "rows, number first"): hooked(rcc, kind); points(rcc, f"rc.2 contract project after the guide, sessions: {kind}")
