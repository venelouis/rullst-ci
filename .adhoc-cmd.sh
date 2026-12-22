nproc; free -g | sed -n 2p; cargo test -p rullst-supervision --all-features 2>&1 | tail -15
