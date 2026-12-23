set +e
rustup toolchain install nightly-2026-08-21 --profile minimal >/dev/null 2>&1
python3 .github/public-api.py rullst-security; echo "RC api $?"; echo DIFF-BEGIN; git diff --no-color -- .github/public-api; echo DIFF-END
