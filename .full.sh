set +e
sudo mkdir -p /mnt/s
T() { sudo umount /mnt/s 2>/dev/null; sudo mount -t tmpfs -o size=36M,mode=777 tmpfs /mnt/s; FULL=/mnt/s cargo test -p rullst-core --features drivers-all --lib opt_full_disk -- --nocapture 2>&1 | grep -E "^error|FULL" -A3; }
echo new; T; echo without the line; sed -i '/with_suffix(&partial, "-journal")/d' rullst-core/src/db/backup/previous.rs; git diff --stat; T
