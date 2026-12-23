set +e
rustup toolchain install nightly-2026-08-21 --profile minimal >/dev/null 2>&1
python3 .github/public-api.py --check rullst-security; echo "RC api $?"
