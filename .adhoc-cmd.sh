cargo fetch --locked; cargo build -q -p cargo-rullst --bins; export ONLY=late,sessions,sequences SEQUENCES=15; python3 review310/drive.py mysql mariadb
