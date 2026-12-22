### Fixed

- Compile errors that name the fix: a value that `html!` cannot write says how
  to interpolate it; an unknown `#[orm(..)]`, `#[sqlx(..)]` or `#[nexus(..)]`
  option or Nexus field kind lists the valid ones and suggests the nearest;
  `routes!` with an unsupported method lists the methods it has.
- Compile errors that point at the cause instead of the whole macro or item: an
  unterminated `html!` comment, a missing `default` in `i18n::catalog!`, an
  unknown `#[nexus(kind = "..")]`, and `#[nexus(primary_key = "..")]` or
  `#[nexus(tenant = "..")]` naming a column that does not exist.
