### Fixed

- In 13.1.0-rc.2, a program that held several calls of `hash_password_async`,
  `verify_password_async` or `LocalAttachmentInspector` without polling them,
  as `buffer_unordered` and `select!` do, while it awaited one more could stop
  for good, and with it every later call of the process. A call that waits no
  longer owns a place. The limits, the arrival order and the effect of
  dropping a call are the same. Password hashing now runs on threads of its
  own instead of Tokio's blocking pool, and a waiting attachment scan holds
  its copy of the content.
