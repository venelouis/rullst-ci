cargo test -q -p rullst-ai -p rullst-security --lib --tests 2>&1 | grep -E "test result|FAILED|panicked|error" 
