cargo check -p rullst-ai -p rullst-security --examples --keep-going 2>&1 | grep -E "^(error|warning: unused)" -A12 | head -150; echo checked
