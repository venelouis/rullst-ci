rustup toolchain install nightly-2026-08-21 --profile minimal >/dev/null 2>&1
for c in rullst-core rullst-nexus rullst-security rullst; do python3 .github/public-api.py --check $c 2>&1 | tail -4 || { echo "API FAIL $c"; exit 1; }; done
curl -sSfL https://github.com/obi1kenobi/cargo-semver-checks/releases/latest/download/cargo-semver-checks-x86_64-unknown-linux-gnu.tar.gz | tar xz -C ~/.cargo/bin
for c in rullst-core rullst-nexus; do bash .github/check-semver.sh $c 2>&1 | tail -8; done
