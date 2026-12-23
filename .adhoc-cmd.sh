set +e
curl -sSfL https://github.com/obi1kenobi/cargo-semver-checks/releases/latest/download/cargo-semver-checks-x86_64-unknown-linux-gnu.tar.gz | tar xz -C ~/.cargo/bin; cargo semver-checks --version
bash .github/check-semver.sh rullst-security 2>&1 | tail -15; echo "RC semver ${PIPESTATUS[0]}"
