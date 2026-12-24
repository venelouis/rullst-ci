#!/usr/bin/env python3
"""Projects of the 13.0.0 CLI and of the ac882187 CLI: which rules the reviewed
CLI reports, and the guide's manual steps followed to the letter."""
import json, os, pathlib, re, shutil, subprocess, sys, tempfile
ROOT = pathlib.Path(__file__).resolve().parent.parent
W = pathlib.Path(tempfile.mkdtemp(prefix="review310up-"))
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
rc2 = W / "rc2"
sh(["git", "worktree", "add", "--detach", str(rc2), "ac882187"], ROOT)
sh(["cargo", "build", "-p", "cargo-rullst", "--bins"], rc2, dict(BASE, CARGO_TARGET_DIR=str(W / "t-rc2")))
RC2 = cli("rc2", W / "t-rc2/debug/cargo-rullst")
shutil.rmtree(W / "t-rc2")
sh(["cargo", "install", "cargo-rullst", "--version", "13.0.0", "--locked", "--root", str(W / "i13")], ROOT, dict(BASE, CARGO_TARGET_DIR=str(W / "t-13")))
OLD = cli("13.0.0", W / "i13/bin/cargo-rullst")
shutil.rmtree(W / "t-13")
for n, e in (("new", NEW), ("rc2", RC2), ("13.0.0", OLD)):
    print("RESULT cli", n, subprocess.run(["cargo", "rullst", "--version"], env=e, cwd=W, text=True, capture_output=True).stdout.strip())
CODES = ("V13-MFA-ATTEMPT-LIMIT", "V13-MFA-STEP-UP-SHARE", "V13-PASSWORD-RESET-COOLDOWN")
def rules(app, label, extra=()):
    r = subprocess.run(["cargo", "rullst", "upgrade", "--dry-run", "--json", *extra], cwd=app, env=NEW, text=True, capture_output=True)
    try: plan = json.loads(r.stdout)
    except Exception: print("RESULT rules", label, "no JSON", r.returncode, (r.stdout + r.stderr)[-600:]); return
    found = [(f["code"], f.get("path") or f.get("file"), f.get("line")) for f in plan["source_findings"] if f["code"] in CODES]
    print("RESULT rules", label, found or "none of the three", flush=True)
def new(env, name, blueprint, mfa=True, cwd=None):
    app = W / name
    sh(["cargo", "rullst", "new", str(app), "--default", "--blueprint", blueprint, "--database", "sqlite", "--skip-initial-migration"], cwd or W, env)
    if blueprint == "blank": sh(["cargo", "rullst", "auth"], app, env)
    if mfa: print(sh(["cargo", "rullst", "make:mfa"], app, env).stdout[-1500:])
    return app
apps = {}
for key, env, cwd in (("13.0.0", OLD, W), ("rc2", RC2, rc2), ("new", NEW, ROOT)):
    apps[key, "saas"] = new(env, f"saas-{key}".replace(".", "-"), "saas", cwd=cwd)
    apps[key, "auth"] = new(env, f"auth-{key}".replace(".", "-"), "blank", cwd=cwd)
    apps[key, "none"] = new(env, f"none-{key}".replace(".", "-"), "blank", mfa=False, cwd=cwd)
for (key, kind), app in apps.items():
    rules(app, f"{key} {kind}")
    if key == "13.0.0": rules(app, f"{key} {kind} --from 13.0.0", ("--from", "13.0.0"))
CH = "src/controllers/mfa/challenge.rs"
fresh = apps["new", "auth"]
rc = apps["rc2", "saas"]
original = (rc / CH).read_text()
def one(text, a, b, n=1):
    assert text.count(a) == n, (a, text.count(a)); return text.replace(a, b)
# The new CLI's make:mfa in projects of earlier CLIs without it, formatted and not.
for key in ("13.0.0", "rc2"):
    app = W / f"later-{key}".replace(".", "-")
    shutil.copytree(apps[key, "none"], app)
    sh(["cargo", "rullst", "make:mfa", *(["--allow-older-rullst"] if key == "13.0.0" else [])], app, NEW); rules(app, f"{key} project, make:mfa of the new CLI")
app = W / "later-saas"
sh(["cargo", "rullst", "new", str(app), "--default", "--blueprint", "saas", "--database", "sqlite", "--skip-initial-migration"], W, OLD)
out = sh(["cargo", "rullst", "make:mfa", "--allow-older-rullst"], app, NEW).stdout
print("RESULT 13.0.0 SaaS + new make:mfa mounted:", "Mounted GET /account/security" in out, "login hook:", "second_step_at" in (app / "src/controllers/auth_controller.rs").read_text())
# Hand-edited files.
def variant(label, text):
    (rc / CH).write_text(text); rules(rc, f"rc2 file, {label}")
variant("renamed constant MAX_CODES", original.replace("MAX_ATTEMPTS", "MAX_CODES"))
variant("comment names STEP_UP_ATTEMPTS", original + "\n// STEP_UP_ATTEMPTS\n")
variant("doc comment names STEP_UP_ATTEMPTS", original + "\n/// STEP_UP_ATTEMPTS\nfn unused() {}\n")
sql = '"UPDATE mfa_challenges SET attempts = attempts + 1 WHERE user_id = ? AND attempts < ? AND expires_at > ?"'
variant("SQL wrapped over lines", one(original, sql, '"UPDATE mfa_challenges\n         SET attempts = attempts + 1\n         WHERE user_id = ? AND attempts < ? AND expires_at > ?"'))
variant("SQL wrapped with backslashes", one(original, sql, '"UPDATE mfa_challenges SET attempts = attempts + 1 \\\n         WHERE user_id = ? AND attempts < ? AND expires_at > ?"'))
variant("limit written in the SQL (attempts < 2)", one(original, sql, '"UPDATE mfa_challenges SET attempts = attempts + 1 WHERE user_id = ? AND attempts < 2 AND expires_at > ?"'))
variant("reviewed marker", one(original, "        " + sql, "        // rullst-upgrade: reviewed V13-MFA-STEP-UP-SHARE: own limit\n        " + sql))
variant("own lower constant OWN_LIMIT bound", one(original, ".bind(MAX_ATTEMPTS)\n                .bind(now)", ".bind(OWN_LIMIT)\n                .bind(now)") + "\nconst OWN_LIMIT: i32 = 2;\n")
# The guide by hand: step 1 alone, then step 2.
hand = one(original, "pub const MAX_ATTEMPTS: i32 = 5;", "pub const MAX_ATTEMPTS: i32 = 5;\npub const STEP_UP_ATTEMPTS: i32 = 2;")
variant("only the constant added, not bound", hand)
head, tail = hand.split("async fn count_step_up(")
hand = head + "async fn count_step_up(" + one(tail, ".bind(MAX_ATTEMPTS)", ".bind(STEP_UP_ATTEMPTS)")
variant("step 1 of the guide only", hand)
hand = one(hand, "SET id_hash = ?, target = ?, session_epoch = ? WHERE", "SET id_hash = ?, target = ?, session_epoch = ?, expires_at = ? WHERE")
at = hand.index("async fn replace("); hand = hand[:at] + hand[at:].replace(".bind(issue.epoch)", ".bind(issue.epoch)\n            .bind(now.saturating_add(CHALLENGE_SECONDS))", 1)
variant("both steps of the guide", hand)
def code_only(text): return re.sub(r"\s+", "", "\n".join(l for l in text.split("#[cfg(test)]\nmod tests")[0].splitlines() if not l.strip().startswith("//")))
print("RESULT by hand equals the new file but for comments:", code_only(hand) == code_only((fresh / CH).read_text()))
PROBE = (ROOT / "review310/probe.rs").read_text()
def clocked(app):
    p = app / CH; p.write_text(one(p.read_text(), "fn unix_now() -> i64 {\n", "fn unix_now() -> i64 {\n    #[cfg(test)]\n    return super::probe::now();\n    #[cfg(not(test))]\n"))
    f = app / "src/controllers/mfa/factor.rs"
    sig = "pub async fn verify_second_factor(user_id: i32, code: &str) -> Result<(), MfaError> {\n"
    f.write_text(one(f.read_text(), sig, sig + "    #[cfg(test)]\n    super::probe::checked(user_id, code);\n"))
    (app / "src/controllers/mfa/probe.rs").write_text(PROBE)
    with (app / "src/controllers/mfa.rs").open("a") as c: c.write("\n#[cfg(test)]\nmod probe;\n")
    m = app / "Cargo.toml"; t = m.read_text()
    m.write_text(t.replace("[dev-dependencies]\n", '[dev-dependencies]\ntower = { version = "0.5", features = ["util"] }\n', 1) if "[dev-dependencies]" in t else t + '\n[dev-dependencies]\ntower = { version = "0.5", features = ["util"] }\n')
def results(r):
    lines = r.stdout.splitlines()
    print("\n".join(l for l in lines if "RESULT" in l or "panicked" in l or l.startswith("error") or "test result" in l), flush=True)
    if r.returncode:
        at = next((i for i, l in enumerate(lines) if "panicked" in l or l.startswith("error")), 0)
        print("---- tail\n" + "\n".join(lines[max(0, at-3):at+60]), flush=True)
def probe(app, only, variant):
    env = dict(BASE, PROBE_DATABASE_URL=f"sqlite://{app}/probe.db?mode=rwc", VARIANT=variant, ONLY=only, SEQUENCES="20")
    env["DATABASE_URL"] = env["PROBE_DATABASE_URL"]
    results(sh(["cargo", "test", "review_probe", "--", "--nocapture", "--test-threads=1"], app, env, check=False))
# rc2 project, by hand: warnings and behaviour. Dependencies: this checkout.
def point(app):
    m = app / "Cargo.toml"; t = m.read_text()
    t = t.replace(str(rc2), str(ROOT))
    if "13.0.0" in t: t = re.sub(r'"=?13\.0\.0"', '"=13.1.0-rc.2"', t)
    crates = sorted(p.parent.name for p in ROOT.glob("rullst*/Cargo.toml"))
    if str(ROOT) not in t: t += "\n[patch.crates-io]\n" + "".join(f'{c} = {{ path = "{ROOT}/{c}" }}\n' for c in crates)
    m.write_text(t); shutil.copy(ROOT / "Cargo.lock", app / "Cargo.lock")
point(rc)
r = sh(["cargo", "clippy", "--all-targets", "--", "-D", "warnings"], rc, check=False); print("RESULT rc2 project, by hand: clippy", r.returncode); 
if r.returncode: print("\n".join(r.stdout.splitlines()[-60:]))
print("RESULT rc2 project, by hand: fmt", subprocess.run(["cargo", "fmt", "--check"], cwd=rc, env=BASE, capture_output=True).returncode)
fixed_doc = "/// " + sql.strip('"') + "\n" + hand.replace("STEP_UP_ATTEMPTS", "OWN_SHARE")
one_literal = fixed_doc.replace(sql, sql.replace("attempts = attempts + 1 WHERE", "attempts = 1 + attempts WHERE"))
(rc / CH).write_text(original if False else one_literal); rules(rc, "rc2 file, the statement only in a doc comment")
(rc / CH).write_text(hand)
if not os.environ.get("SHORT"): clocked(rc); probe(rc, "sequences,everywhere,limited,outsiders", "reviewed")
# 13.0.0 SaaS project, the older item of the guide.
old = apps["13.0.0", "saas"]
point(old)
def warnings(label, app):
    subprocess.run(["touch", str(app / "src/main.rs")])
    r = sh(["cargo", "check", "--all-targets"], app, check=False)
    lines = r.stdout.splitlines()
    found = [l + " " + next((m.strip() for m in lines[i:i+3] if "-->" in m), "") for i, l in enumerate(lines) if l.startswith("warning") or l.startswith("error")]
    print(f"RESULT {label}: exit {r.returncode}"); [print("RESULT   ", f) for f in found]
warnings("13.0.0 project on this checkout before the guide", old)
sh(["cargo", "rullst", "make:migration", "add_session_epoch_to_mfa_challenges"], old, NEW)
migration = next((old / "src/migrations").glob("m*add_session_epoch_to_mfa_challenges*.rs"))
print(migration.read_text())
(W / "migration.txt").write_text(migration.name)
name = migration.stem
migration.write_text(f'''use rullst::db::async_trait;
use rullst::db::schema::Migration;
use rullst::db::{{Orm, sqlx}};

pub struct MigrationImpl;

#[async_trait]
impl Migration for MigrationImpl {{
    fn name(&self) -> &'static str {{
        "{name}"
    }}

    async fn up(&self) -> Result<(), rullst::orm::Error> {{
        sqlx::query("ALTER TABLE mfa_challenges ADD COLUMN session_epoch BIGINT NOT NULL DEFAULT 0")
            .execute(Orm::pool()?)
            .await?;
        Ok(())
    }}

    async fn down(&self) -> Result<(), rullst::orm::Error> {{
        Ok(())
    }}
}}
''')
for f in ("challenge.rs", "factor.rs", "account.rs"):
    shutil.copy(fresh / "src/controllers/mfa" / f, old / "src/controllers/mfa" / f)
rules(old, "13.0.0 saas after step 2", ("--from", "13.0.0"))
c = old / "src/controllers/mfa.rs"; t = c.read_text(); n = (fresh / "src/controllers/mfa.rs").read_text()
t = one(t, "pub use challenge::second_step;\n", "pub use challenge::second_step;\npub use challenge::second_step_at;\npub use challenge::verify_step_up;\n")
t = one(t, "let removed = match verify_second_factor(user_id, &form.code).await {", "let removed = match verify_step_up(user_id, &form.code).await {")
def block(text, call):
    a = text.index("    match " + call); depth = 0
    for i in range(a, len(text)):
        depth += (text[i] == "{") - (text[i] == "}")
        if depth == 0 and text[i] == "}": return text[a:i+1]
t = one(t, block(t, "account::sign_in_cookie(user_id, "), block(n, "account::sign_in_cookie(user_id, "))
t = one(t, block(t, "account::sign_in_cookie(challenge.account_id, "), "    let epoch = Some(challenge.epoch);\n" + block(n, "account::sign_in_cookie(challenge.account_id, "))
c.write_text(t)
a = old / "src/controllers/auth_controller.rs"
a.write_text(one(a.read_text(), 'mfa::second_step(user.id, "/dashboard")', 'mfa::second_step_at(user.id, user.session_epoch, "/dashboard")'))
rules(old, "13.0.0 saas after the guide", ("--from", "13.0.0"))
r = sh(["cargo", "check", "--all-targets"], old, check=False); print("RESULT 13.0.0 project after the guide: check", r.returncode, "warnings", r.stdout.count("\nwarning"))
if r.returncode: print("\n".join(r.stdout.splitlines()[-80:]))
warnings("13.0.0 project after the guide", old)
sys.exit(0) if os.environ.get("SHORT") else None
clocked(old); probe(old, "sequences,everywhere,limited,outsiders", "reviewed")
# The authentication contract.
def contract(key, env, cwd):
    app = W / f"contract-{key}"
    sh(["cargo", "rullst", "new", str(app), "--default", "--blueprint", "saas", "--database", "sqlite", "--skip-initial-migration"], cwd, env)
    (app / "src/models/user.rs").rename(app / "src/models/account.rs")
    for p in (app / "src").rglob("*.rs"):
        s = p.read_text(); m = s.replace("models::user::", "models::account::").replace("pub mod user;", "pub mod account;")
        if m != s: p.write_text(m)
    ref = subprocess.check_output(["git", "show", ("HEAD" if key == "new" else "ac882187") + ":cargo-rullst/src/generators/auth_contract/reference.rs.template"], cwd=ROOT, text=True)
    (app / "src/auth_contract.rs").write_text(ref.replace("crate::models::user::User", "crate::models::account::User"))
    for p in ("src/lib.rs", "src/main.rs"):
        if (app / p).exists() and "pub mod migrations;" in (app / p).read_text():
            (app / p).write_text((app / p).read_text().replace("pub mod migrations;", "pub mod auth_contract;\npub mod migrations;", 1)); break
    print(sh(["cargo", "rullst", "make:mfa"], app, env).stdout[-1500:])
    shutil.copy(ROOT / "review310/contract_probe.rs", app / "src/controllers/mfa/contract_probe.rs")
    with (app / "src/controllers/mfa.rs").open("a") as c: c.write("\n#[cfg(test)]\nmod contract_probe;\n")
    m = app / "Cargo.toml"; t = m.read_text()
    m.write_text(t.replace("[dev-dependencies]\n", '[dev-dependencies]\ntower = { version = "0.5", features = ["util"] }\n', 1) if "[dev-dependencies]" in t else t + '\n[dev-dependencies]\ntower = { version = "0.5", features = ["util"] }\n')
    point(app)
    def run(case):
        results(sh(["cargo", "test", "contract_probe", "--", "--nocapture"], app, dict(BASE, CASE=f"{key}: {case}"), check=False))
    rules(app, f"contract {key}")
    run("as generated")
    con = app / "src/auth_contract.rs"; acc = app / "src/controllers/mfa/account.rs"
    con.write_text(con.read_text().replace("    pub id: i32,\n", "    pub id: i32,\n    pub session_epoch: i64,\n", 1).replace("            id: user.id,\n", "            id: user.id,\n            session_epoch: user.session_epoch,\n", 1))
    run("field in the contract only")
    acc.write_text(one(acc.read_text(), "epoch: 0,", "epoch: account.session_epoch,"))
    run("both lines of the CLI reference")
    con.write_text(con.read_text().replace("session_epoch: user.session_epoch,", "session_epoch: 0,", 1))
    run("the field is always 0")
contract("new", NEW, ROOT)
contract("rc2", RC2, rc2)
sh(["git", "worktree", "remove", "--force", str(rc2)], ROOT)
