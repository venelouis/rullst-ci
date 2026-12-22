
set +e; cargo test -p rullst-ai -p rullst-mail -p rullst-security --no-fail-fast > o 2>&1; rc=$?; grep -E "^error|panicked|FAILED|durable.*tail|test result: .* [1-9][0-9]+ passed" o; exit $rc
