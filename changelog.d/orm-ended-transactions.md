### Fixed

- `rullst-orm`: after the database rolled back a whole `Orm::transaction`
  because one statement failed (a MySQL/MariaDB deadlock, MariaDB's snapshot
  conflict 1020, SQLite `ON CONFLICT ROLLBACK`), a closure that ignored the
  error went on outside the transaction: its later statements committed on
  their own and the call could return `Ok`. Later ORM calls in that closure
  and the call itself now fail with `DatabaseError`, also in a
  `#[rullst_orm::test]` sandbox.
- `rullst-orm`: on PostgreSQL, a closure that ignored a failed statement and
  then a failed generated save could store part of its work: with SQLx 0.9.0
  the statements after that save committed on their own, and with 0.9.1 the
  transaction could go on from the savepoint of an earlier rolled back nested
  call, without the work since. Later ORM calls in that closure now fail and
  nothing is stored.
- `rullst-orm`: `Orm::init` with `sqlite:////absolute/path.db` created an empty
  file under the working directory instead of the absolute path, which SQLx
  then failed to open.
