
set +e
sed -i "s/blocking::inspect(\*self, attachment).await/self.inspect_local(attachment)/" rullst-mail/src/inspection.rs
sed -i "s/job.delivery_id.as_deref()/None/" rullst-mail/src/facade.rs
sed -i "s/wait.min(CLOCK_CHECK)/wait/" rullst-core/src/scheduler.rs
git checkout -q HEAD^ -- rullst-ai/src/ai/rag/memory.rs rullst-messaging/src/redis_streams/transport.rs
git diff --stat HEAD
cargo test --locked -p rullst-mail --lib inspection::blocking 2>&1 | tail -20
cargo test --locked -p rullst-mail --test delivery_identity 2>&1 | tail -20
cargo test --locked -p rullst-core --lib wall_clock_changes 2>&1 | tail -20
cargo test --locked -p rullst-ai --test rag_memory_allocation 2>&1 | tail -20
cargo test --locked -p rullst-messaging --all-features --lib a_script_error 2>&1 | tail -20
