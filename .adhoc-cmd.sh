cargo fetch --locked; cargo build -q -p cargo-rullst --bins; SEQUENCES=40 python3 review310/drive.py postgres
