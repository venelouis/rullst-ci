set +e
cargo test -p rullst-core --features drivers-all --lib --no-run 2>&1 | grep -E "^error|-->|Finished" -A6
T() { echo "=== OPT=[$OPT] ${1:-}"; cargo test -p rullst-core --features drivers-all --lib -- --nocapture --test-threads=2 db::backup > out.txt 2>&1; grep -E "FAILED|test result|WRITERS|changed the files|dropped after|OPT:" out.txt | sort -u | cut -c1-230; }
for o in "" immutable readonly copy link link-unlink guard probe; do export OPT=$o; T; done
if [ "$RUNNER_OS" = Linux ]; then
  truncate -s 1500M fat.img; mkfs.vfat fat.img >/dev/null; sudo mkdir -p /mnt/fat; sudo mount -o loop,uid=$(id -u) fat.img /mnt/fat
  export TMPDIR=/mnt/fat; for o in "" probe; do export OPT=$o; T "on vfat"; done
fi
