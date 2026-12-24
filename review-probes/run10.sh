set -u
R=rullst-security/tests/review_traps.rs
cp review-probes/review_traps.rs $R
sed -i '/^\/\/\/ How the list grows/,$d' $R
probe() { cargo test -q -p rullst-security --all-features --test review_traps review_all -- --nocapture 2>&1 | grep -E "^error|^== (late|static|counting|routes-2000 |slug|deep|routed|size-(1|64) )|up after|/static/|/.env|/old" ; }
echo "## head"; probe
echo "## head without the early with_state"
sed -i 's/app.clone().with_state::<()>(())/app.clone()/' rullst-core/src/server/unmatched.rs; probe
git checkout -q rullst-core
echo "## with the mount's shape instead of the special case"
python3 - <<'X'
p='rullst-core/src/server/unmatched.rs'
s=open(p).read()
a='''    let probe = app.clone().layer(answer).merge(axum::Router::new());
'''
b='''    let mount = axum::Router::new().nest_service(
        "/static",
        tower::service_fn(|_: Request| std::future::ready(Ok::<_, Infallible>(Response::new(Body::empty())))),
    );
    let probe = app.clone().layer(answer).merge(mount);
'''
assert a in s; s=s.replace(a,b)
c='''        if is_static_path(path) {
            return true;
        }
        let mut'''
assert c in s; s=s.replace(c,'        let mut')
open(p,'w').write(s)
X
git diff --stat; probe
cargo test -q -p rullst-core --all-features --lib -- unmatched honeypot 2>&1 | grep -E "test result|FAILED|panicked|error"
cargo test -q -p rullst-security --all-features --test honeypot_unmatched_paths 2>&1 | grep -E "test result|FAILED|panicked|error"
git checkout -q rullst-core; rm $R
echo "## end"
