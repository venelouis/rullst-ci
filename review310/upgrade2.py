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
FUNCTION = textwrap.dedent(item.split("```rust,ignore\n")[1].split("```")[0])
SET = re.search(r"`(SET id_hash = .*?) WHERE …`", item).group(1)
print("RESULT the guide's SET:", SET)
def by_hand(text, steps=2):
    t = one(text, "pub const MAX_ATTEMPTS: i32 = 5;", "pub const MAX_ATTEMPTS: i32 = 5;\npub const STEP_UP_ATTEMPTS: i32 = 2;")
    head, tail = t.split("async fn count_step_up(")
    t = head + "async fn count_step_up(" + one(tail, ".bind(MAX_ATTEMPTS)", ".bind(STEP_UP_ATTEMPTS)")
    if steps == 1: return t
    t = one(t, "SET id_hash = ?, target = ?, session_epoch = ? WHERE", SET + " WHERE")
    at = t.index("async fn replace(")
    return t[:at] + t[at:].replace(".bind(issue.epoch)", ".bind(issue.epoch)" + "\n            .bind(now.saturating_add(CHALLENGE_SECONDS))" * 2, 1)
def function(text, name):
    a = text.index(f"pub(super) async fn {name}("); return text[a:text.index("\n}\n", a) + 3]
# --- new project, and rc.2 SaaS project
fresh = saas(NEW, "fresh", ROOT); sh(["cargo", "rullst", "make:mfa"], fresh, NEW); rules(fresh, "new project")
print("RESULT fmt of the new project", subprocess.run(["cargo", "fmt", "--check"], cwd=fresh, env=NEW, capture_output=True).returncode)
rc = saas(RC2, "rc", rc2); sh(["cargo", "rullst", "make:mfa"], rc, RC2)
original = (rc / CH).read_text()
def variant(label, text): (rc / CH).write_text(text); rules(rc, f"rc.2 file, {label}")
count = '"UPDATE mfa_challenges SET attempts = attempts + 1 WHERE user_id = ? AND attempts < ? AND expires_at > ?"'
declared = one(original, "pub const MAX_ATTEMPTS: i32 = 5;", "pub const MAX_ATTEMPTS: i32 = 5;\npub const STEP_UP_ATTEMPTS: i32 = 2;")
one_step, both = by_hand(original, 1), by_hand(original)
wrapped = lambda s, brk: one(s, count, count.replace(" WHERE", brk + "WHERE"))
only2 = by_hand(original).replace("bind(STEP_UP_ATTEMPTS)", "bind(MAX_ATTEMPTS)")
variant("untouched", original)
variant("constant declared, not bound", declared)
variant("after step 1", one_step)
variant("only step 2", only2)
variant("after both steps", both)
for n, b in (("line break", "\n         "), ("backslash", " \\\n         ")):
    variant(f"untouched, SQL wrapped ({n})", wrapped(original, b)); variant(f"both steps, SQL wrapped ({n})", wrapped(both, b))
raw = one(original, count, "r#" + count.replace(" SET", "\n    SET").replace(" WHERE", "\n    WHERE") + "#"); variant("untouched, raw string over lines", raw)
variant("CRLF file, untouched", original.replace("\n", "\r\n"))
variant("both steps, old SQL in // and /* */ and /// and //!", "//! " + count.strip('"') + "\n" + both + "\n/// " + count.strip('"') + "\n// " + count + "\n/* " + count + " */\nfn documented() {}\n")
variant("untouched, marker above the literal", one(original, "        " + count, "        // rullst-upgrade: reviewed V13-MFA-STEP-UP-SHARE: own limit\n        " + count))
variant("both steps, bound through i64::from", both.replace("bind(STEP_UP_ATTEMPTS)", "bind(i64::from(STEP_UP_ATTEMPTS))"))
code_only = lambda t: re.sub(r"\s+", "", "\n".join(l for l in t.split("#[cfg(test)]\nmod tests")[0].splitlines() if not l.strip().startswith("//")))
same = code_only(both).replace("letexpires_at=now.saturating_add(CHALLENGE_SECONDS);", "") == code_only((fresh / CH).read_text()).replace("letexpires_at=now.saturating_add(CHALLENGE_SECONDS);", "").replace(".bind(expires_at)", ".bind(now.saturating_add(CHALLENGE_SECONDS))")
print("RESULT by hand equals the new challenge.rs but for comments and a local name:", same)
(rc / CH).write_text(both); point(rc)
r = sh(["cargo", "clippy", "--all-targets", "--", "-D", "warnings"], rc, check=False); print("RESULT rc.2 SaaS by hand: clippy", r.returncode)
if r.returncode: print("\n".join(r.stdout.splitlines()[-60:]))
def clocked(app):
    p = app / CH; p.write_text(one(p.read_text(), "fn unix_now() -> i64 {\n", "fn unix_now() -> i64 {\n    #[cfg(test)]\n    return super::probe::now();\n    #[cfg(not(test))]\n"))
    f = app / "src/controllers/mfa/factor.rs"; sig = "pub async fn verify_second_factor(user_id: i32, code: &str) -> Result<(), MfaError> {\n"
    f.write_text(one(f.read_text(), sig, sig + "    #[cfg(test)]\n    super::probe::checked(user_id, code);\n"))
    shutil.copy(ROOT / "review310/probe.rs", app / "src/controllers/mfa/probe.rs")
    with (app / "src/controllers/mfa.rs").open("a") as c: c.write("\n#[cfg(test)]\nmod probe;\n")
    dev(app)
clocked(rc); url = f"sqlite://{rc}/probe.db?mode=rwc"
results(sh(["cargo", "test", "review_probe", "--", "--nocapture", "--test-threads=1"], rc, dict(BASE, PROBE_DATABASE_URL=url, DATABASE_URL=url, VARIANT="reviewed", ONLY="sequences,floods,limited,sessions", SEQUENCES="20"), check=False))
# --- the sibling rules on a 13.0.0 project
old = saas(OLD, "old", W); sh(["cargo", "rullst", "make:mfa"], old, OLD)
RS = "src/models/password_reset.rs"; o1, o2 = (old / CH).read_text(), (old / RS).read_text()
rules(old, "13.0.0 untouched")
def wrap_in(text, start, at):
    assert text.count(start) >= 1, start; return text.replace(start, start.replace(at, "\n            " + at), 1)
(old / CH).write_text(wrap_in(o1, "SELECT attempts, expires_at FROM mfa_challenges", "FROM")); (old / RS).write_text(wrap_in(o2, "SELECT created_at FROM password_reset_tokens", "FROM"))
rules(old, "13.0.0, both statements wrapped")
(old / CH).write_text("//! SELECT attempts, expires_at FROM mfa_challenges\n" + (fresh / CH).read_text()); (old / RS).write_text("//! SELECT created_at FROM password_reset_tokens\n" + (fresh / RS).read_text())
rules(old, "13.0.0 with the new files, the old statements in doc comments", ("--from", "13.0.0"))
# --- the contract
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
HOOKED = {}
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
def lint(app, label):
    r = sh(["cargo", "clippy", "--all-targets", "--", "-D", "warnings"], app, check=False); print(f"RESULT {label}: clippy", r.returncode)
    if r.returncode: print("\n".join(r.stdout.splitlines()[-40:]))
new = contract("new", NEW, ROOT, None); add_epoch(new); 
print("RESULT the guide's function is the generated one:", FUNCTION.strip() == function((new / ACC).read_text(), "sign_in_cookie").strip())
point(new); lint(new, "contract, new CLI, with an epoch"); install(new)
KINDS = ("cookie", "rows, number first", "rows, number last")
for kind in KINDS: hooked(new, kind); points(new, f"new order, sessions: {kind}")
before = subprocess.check_output(["git", "show", "0c23d927e:cargo-rullst/src/generators/auth/mfa/account_contract.rs.template"], cwd=ROOT, text=True)
acc = new / ACC; now_text = acc.read_text()
acc.write_text(one(now_text, function(now_text, "sign_in_cookie"), function(before, "sign_in_cookie")))
for kind in KINDS[:1]: hooked(new, kind); points(new, f"order of 0c23d927e, sessions: {kind}")
# the ac882187 contract project, the guide to the letter
rcc = contract("rc2", RC2, rc2, "ac882187"); rules(rcc, "rc.2 contract project untouched")
(rcc / CH).write_text(by_hand((rcc / CH).read_text())); rules(rcc, "rc.2 contract project after both steps")
add_epoch(rcc); t = (rcc / ACC).read_text(); (rcc / ACC).write_text(one(t, function(t, "sign_in_cookie"), FUNCTION))
point(rcc); lint(rcc, "rc.2 contract project after the guide"); install(rcc); hooked(rcc, "cookie"); points(rcc, "rc.2 contract project after the guide")
# the 13.0.0 contract project: the older item with its three changes, then the function
oc = contract("old", OLD, W, "v13.0.0" if subprocess.run(["git", "rev-parse", "-q", "--verify", "v13.0.0"], cwd=ROOT, capture_output=True).returncode == 0 else "ac882187")
rules(oc, "13.0.0 contract project untouched")
for f in ("challenge.rs", "factor.rs"): shutil.copy(fresh / "src/controllers/mfa" / f, oc / "src/controllers/mfa" / f)
t = (oc / ACC).read_text()
t = one(t, "    pub email: String,\n}", "    pub email: String,\n    pub epoch: i64,\n}")
t = one(t, "            email: account.email,\n", "            email: account.email,\n            epoch: 0,\n")
s = function(t, "sign_in_cookie"); print(s)
t = one(t, s, one(one(s, "    id: i32,\n" if "    id: i32,\n" in s else "id: i32, ", "    id: i32,\n    _epoch: Option<i64>,\n" if "    id: i32,\n" in s else "id: i32, _epoch: Option<i64>, "), "Result<String, MfaError>", "Result<Option<String>, MfaError>").replace(".map_err(unavailable)", ".map(Some).map_err(unavailable)"))
(oc / ACC).write_text(t)
c = oc / "src/controllers/mfa.rs"; t = c.read_text(); n = (fresh / "src/controllers/mfa.rs").read_text()
def block(text, call):
    a = text.index("    match " + call); depth = 0
    for i in range(a, len(text)):
        depth += (text[i] == "{") - (text[i] == "}")
        if depth == 0 and text[i] == "}": return text[a:i+1]
t = one(t, "pub use challenge::second_step;\n", "pub use challenge::second_step;\npub use challenge::second_step_at;\npub use challenge::verify_step_up;\n")
t = one(t, "let removed = match verify_second_factor(user_id, &form.code).await {", "let removed = match verify_step_up(user_id, &form.code).await {")
t = one(t, block(t, "account::sign_in_cookie(user_id, "), block(n, "account::sign_in_cookie(user_id, "))
t = one(t, block(t, "account::sign_in_cookie(challenge.account_id, "), "    let epoch = Some(challenge.epoch);\n" + block(n, "account::sign_in_cookie(challenge.account_id, "))
c.write_text(t)
m = oc / "src/migrations"; mig = next(m.glob("m*_create_user_mfa_factors_table.rs"))
mig.write_text(re.sub(r"(expires_at BIGINT NOT NULL)\)", r"\1, session_epoch BIGINT NOT NULL DEFAULT 0)", mig.read_text()))
add_epoch(oc); point(oc); rules(oc, "13.0.0 contract project after the older item", ("--from", "13.0.0"))
shutil.copytree(oc, W / "contract-old-noepochfn"); part = W / "contract-old-noepochfn"
install(part); hooked(part, "cookie"); points(part, "13.0.0 contract project, older item and the two lines, function not yet replaced")
t = (oc / ACC).read_text(); (oc / ACC).write_text(one(t, function(t, "sign_in_cookie"), FUNCTION))
install(oc); hooked(oc, "cookie"); points(oc, "13.0.0 contract project after the guide and the function")
