sed -i '/^serde = /s/, features = \["derive"\]//' Cargo.toml; git diff --stat -- Cargo.toml
for d in rullst-iot rullst-privacy rullst-orm; do echo "== $d/fuzz"; RUSTFLAGS="--cfg fuzzing" cargo check --locked --bins --manifest-path $d/fuzz/Cargo.toml 2>&1 | grep -E "^error|Finished" | sort | uniq -c | head -4; done
for d in rullst-iot rullst-privacy rullst-orm; do cargo metadata --locked --manifest-path $d/fuzz/Cargo.toml --format-version 1 --filter-platform x86_64-unknown-linux-gnu >/dev/null 2>&1; echo "$d lock check rc=$?"; done
cargo check --workspace --all-features 2>&1 | grep -E "^error|Finished" | sort | uniq -c | head -4
