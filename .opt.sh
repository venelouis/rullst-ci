set +e
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
[ "$RUNNER_OS" = Linux ] && sudo rm -rf /usr/local/lib/android /usr/share/dotnet /opt/ghc; df -h . | tail -1
cargo test -p rullst-core --features drivers-all --lib --no-run 2>&1 | grep -E "^error|-->|Finished" -A6
T() { echo "=== OPT=[$OPT] ${1:-}"; cargo test -p rullst-core --features drivers-all --lib -- --nocapture --test-threads=2 db::backup > out.txt 2>&1; grep -E "FAILED|test result|WRITERS|changed the files|dropped after|OPT:" out.txt | sort -u | cut -c1-230; }
for o in "" immutable readonly copy link link-unlink guard probe linklock; do export OPT=$o; T; done
if [ "$RUNNER_OS" = Linux ]; then
  truncate -s 1200M fat.img; mkfs.vfat fat.img >/dev/null; sudo mkdir -p /mnt/fat; sudo mount -o loop,uid=$(id -u) fat.img /mnt/fat
  export TMPDIR=/mnt/fat; for o in "" probe linklock; do export OPT=$o; T "on vfat"; done
fi
