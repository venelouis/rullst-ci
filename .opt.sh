set +e
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
cargo test -p rullst-core --features drivers-all --lib --no-run 2>&1 | tail -2
truncate -s 12G s.img; mkfs.ext4 -q s.img; sudo mkdir -p /mnt/s; sudo mount -o loop s.img /mnt/s; sudo chmod 777 /mnt/s; export TMPDIR=/mnt/s
for o in "" immutable readonly copy link link-unlink guard; do export OPT=$o; echo "=== OPT=[$o]"; timeout 200 cargo test -p rullst-core --features drivers-all --lib -- --nocapture --test-threads=2 db::backup 2>&1 | head -c 3000000 > out.txt; grep -E "FAILED|test result|WRITERS|changed the files" out.txt | sort -u | cut -c1-200; df -h /mnt/s | tail -1; ls -lS /mnt/s | head -3; rm -rf /mnt/s/*; done
