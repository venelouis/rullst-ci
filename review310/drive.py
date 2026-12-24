#!/usr/bin/env python3
"""Generates one SaaS application per database, installs probe.rs and runs it
with the reviewed challenge.rs and with the candidate's."""
import os, pathlib, re, shutil, subprocess, sys, tempfile
ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / ".github"))
import auth_starter_servers as S
WORK = pathlib.Path(tempfile.mkdtemp(prefix="review310-"))
(WORK / "bin").mkdir()
(WORK / "bin/cargo-rullst").symlink_to(ROOT / "target/debug/cargo-rullst")
ENV = dict(os.environ, PATH=f"{WORK}/bin:{os.environ['PATH']}", RULLST_DISABLE_UPDATE_CHECK="1",
           CARGO_TARGET_DIR=str(ROOT / "target"), CARGO_PROFILE_DEV_DEBUG="0",
           APP_KEY="0123456789abcdef" * 4, RULLST_ENV="development", BILLING_API_KEY="mock_contract",
           BILLING_WEBHOOK_SECRET="mock_contract", BILLING_PROVIDER="stripe")
ENV.pop("DATABASE_URL", None)
CANDIDATE = subprocess.check_output(["git", "show", "ac882187:cargo-rullst/src/generators/auth/mfa/challenge.rs.template"], cwd=ROOT, text=True)
def sh(cmd, cwd, env=ENV, check=True, keep=60):
    print("$", " ".join(map(str, cmd)), flush=True)
    r = subprocess.run(cmd, cwd=cwd, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if r.returncode and check:
        print("\n".join(r.stdout.splitlines()[-keep:])); raise SystemExit(f"failed: {cmd}")
    return r
def once(text, old, new):
    assert text.count(old) == 1, (old, text.count(old)); return text.replace(old, new)
def clocked(source):
    return once(source, "fn unix_now() -> i64 {\n", "fn unix_now() -> i64 {\n    #[cfg(test)]\n    return super::probe::now();\n    #[cfg(not(test))]\n")
bad = []
for name in (sys.argv[1:] or ["sqlite", "postgres", "mysql", "mariadb"]):
    server = next((s for s in S.SERVERS if s.name == name), None)
    app = WORK / f"saas-{name}"
    sh(["cargo", "rullst", "new", str(app), "--default", "--blueprint", "saas", "--database", name, "--skip-initial-migration"], ROOT)
    shutil.copy(ROOT / "Cargo.lock", app / "Cargo.lock")
    out = sh(["cargo", "rullst", "make:mfa"], app).stdout
    print(out)
    fmt = subprocess.run(["cargo", "fmt", "--check"], cwd=app, env=ENV, text=True, capture_output=True)
    print(f"RESULT cargo fmt --check after make:mfa on saas/{name}: {fmt.returncode}\n{fmt.stdout[:1500]}")
    generated = (app / "src/controllers/mfa/challenge.rs").read_text()
    factor = app / "src/controllers/mfa/factor.rs"
    factor.write_text(once(factor.read_text(), "pub async fn verify_second_factor(user_id: i32, code: &str) -> Result<(), MfaError> {\n",
        "pub async fn verify_second_factor(user_id: i32, code: &str) -> Result<(), MfaError> {\n    #[cfg(test)]\n    super::probe::checked(user_id, code);\n"))
    shutil.copy(ROOT / "review310/probe.rs", app / "src/controllers/mfa/probe.rs")
    with (app / "src/controllers/mfa.rs").open("a") as f: f.write("\n#[cfg(test)]\nmod probe;\n")
    manifest = app / "Cargo.toml"; text = manifest.read_text()
    if "[dev-dependencies]" in text: text = text.replace("[dev-dependencies]\n", '[dev-dependencies]\ntower = { version = "0.5", features = ["util"] }\n', 1) if "tower" not in text.split("[dev-dependencies]")[1] else text
    else: text += '\n[dev-dependencies]\ntower = { version = "0.5", features = ["util"] }\n'
    manifest.write_text(text)
    print("main/lib:", [p.name for p in (app / "src").glob("*.rs")])
    fixed = once(generated, "session_epoch = ?, expires_at = ? WHERE", "session_epoch = ?, expires_at = CASE WHEN expires_at < ? THEN ? ELSE expires_at END WHERE")
    fixed = fixed.replace(".bind(now.saturating_add(CHALLENGE_SECONDS))\n            .bind(issue.owner)", ".bind(now.saturating_add(CHALLENGE_SECONDS))\n            .bind(now.saturating_add(CHALLENGE_SECONDS))\n            .bind(issue.owner)", 1)
    assert fixed.count("saturating_add") == generated.count("saturating_add") + 1
    variants = (("reviewed", generated), ("candidate", CANDIDATE), ("fixed", fixed))
    for variant, source in [v for v in variants if v[0] in os.environ.get('VARIANTS', v[0])]:
        (app / "src/controllers/mfa/challenge.rs").write_text(clocked(source))
        db = None
        try:
            if server:
                db = S.Database(server); url = db.start()
            else:
                url = f"sqlite://{app}/{variant}.db?mode=rwc"
            env = dict(ENV, PROBE_DATABASE_URL=url, DATABASE_URL=url, VARIANT=variant)
            r = sh(["cargo", "test", "review_probe", "--", "--nocapture", "--test-threads=1"], app, env, check=False)
            lines = r.stdout.splitlines()
            shown = [l for l in lines if "RESULT" in l or "panicked" in l or l.startswith("error") or "test result" in l]
            print("\n".join(shown), flush=True)
            if r.returncode:
                bad.append(f"{variant} on {name}")
                at = next((i for i, l in enumerate(lines) if "panicked" in l or l.startswith("error")), 0)
                print("---- tail\n" + "\n".join(lines[max(0, at-3):at+40]), flush=True)
            retried = sum("trying it once more" in l for l in lines)
            print(f"RESULT statements retried after a deadlock ({variant}, {name}): {retried}", flush=True)
        finally:
            if db: db.stop()
print("FAILED:", bad)
raise SystemExit(bool(bad))
