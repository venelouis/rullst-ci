cargo fetch --locked; cargo build -q -p cargo-rullst --bins; VARIANTS=reviewed ONLY=refundfloods python3 review310/drive.py sqlite postgres mysql mariadb
