export RULLST_REQUIRE_TESTCONTAINERS=true TESTCONTAINERS_RYUK_DISABLED=true
cargo test -p rullst-nexus --test sql_matrix_postgres --test sql_matrix_mysql --test sql_matrix_mariadb --test masked_forms -- --test-threads=1 2>&1 | grep -vE "Compiling|Download"
cargo test -p rullst-nexus --no-default-features --features strict-mysql --test sql_matrix_mysql --test sql_matrix_mariadb -- --test-threads=1 2>&1 | grep -vE "Compiling|Download"
cargo test -p rullst-nexus --all-features --test sql_matrix_postgres 2>&1 | grep -vE "Compiling|Download"
