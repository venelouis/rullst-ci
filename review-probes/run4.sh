set -u
cp review-probes/review_h2.rs rullst-core/src/server/review_h2.rs
printf '\n#[cfg(test)]\n#[path = "review_h2.rs"]\nmod review_h2;\n' >> rullst-core/src/server/limits.rs
sed -i 's/^\[dev-dependencies\]$/[dev-dependencies]\nhyper = { workspace = true, features = ["http2", "client"] }\nhyper-util = { workspace = true, features = ["http2", "server-auto", "client"] }/' rullst-core/Cargo.toml
cargo test -q -p rullst-core --lib -- review_h2 server::limits --nocapture --test-threads=2 2>&1 | grep -aE "OBS|^error|panicked|test result| --> |^failures|^    "
