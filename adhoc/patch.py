p='cargo-rullst/tests/auth_contract_cli.rs'
s=open(p).read()
a='    let privacy_source ='
assert s.count(a)==1
s=s.replace(a,'''    fs::copy(workspace.join("adhoc/epoch_contract.rs"), root.join("src/controllers/mfa/epoch_contract.rs")).unwrap();
    let c = root.join("src/controllers/mfa.rs");
    let t = fs::read_to_string(&c).unwrap() + "\\n#[cfg(test)]\\nmod epoch_contract;\\n";
    fs::write(&c, t).unwrap();
    let o = Command::new("cargo").current_dir(root).args(["test","epoch_contract","--","--nocapture"]).env("RULLST_ENV","development").env("APP_KEY","k3Jx9vQ2mZ7pLw4RtY8uBn6HsD1fGc5A").env("CARGO_TARGET_DIR", workspace.join("target")).output().unwrap();
    println!("{}", success(o));
'''+a)
open(p,'w').write(s)
