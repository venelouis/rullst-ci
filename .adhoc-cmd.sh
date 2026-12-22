
set +e; cargo test -p rullst-ai -p rullst-mail -p rullst-security --no-fail-fast 2>&1 | grep -E "^error|^warning|-->|panicked|left:|right:|FAILED|durable.*tail|test result" ; exit ${PIPESTATUS[0]}
