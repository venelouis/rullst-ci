set -e
R=$PWD; gcc -shared -fPIC -O1 -o /tmp/shim.so zz-review/shim.c -ldl
CARGO_TARGET_DIR=/tmp/t3 cargo build -q -p rullst-core --features strict-sqlite --example zz_restore
CARGO_TARGET_DIR=/tmp/t3 cargo test -q -p rullst-core --features strict-sqlite --lib db::backup 2>&1 | grep -E 'test result|FAILED|panicked|^error'
set +e
ONLY=empty_keep,empty_nokeep,header_keep,header_nokeep python3 zz-review/drive.py /tmp/t3/debug/examples/zz_restore /tmp/shim.so /tmp/work3 kill,fail_eio,fail_full,cancel,hook_die,hook_stay /tmp/res3.json 2>&1 | cut -c1-200
python3 zz-review/window.py /tmp/res3.json
python3 zz-review/extra.py /tmp/t3/debug/examples/zz_restore /tmp/xwork3 2>&1 | cut -c1-200 | grep running; exit 0
