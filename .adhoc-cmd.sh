R=$PWD; git worktree add -q ../base ac882187a; mkdir -p ../base/rullst-mail/examples; cp rullst-mail/examples/zz_mail.rs ../base/rullst-mail/examples/
for v in base new; do d=$R; [ $v = new ] || d=$R/../$v; (cd $d; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q -p rullst-mail --example zz_mail); done
for r in 1 2 3; do for v in base new; do timeout 60 ../t-$v/release/examples/zz_mail $v || echo "$v: exit $?"; done; done
