### Fixed

- `rullst-messaging`'s Redis broker no longer quarantines a healthy namespace
  when Redis refuses a command, for example one its ACL user may not run,
  before the operation wrote anything. Its scripts now read and check first
  and set the in-progress marker at the first write. A refusal after a partial
  change, and damage found by a check, still quarantine. Keys and stored
  formats are unchanged, so workers of 13.0 and 13.1.0-rc.1 can share the
  namespace.
