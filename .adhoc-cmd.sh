cargo fetch --locked; cargo build -q -p cargo-rullst --bins; export VARIANTS=fixed SEQUENCES=40; python3 review310/drive.py sqlite postgres
