//! Review probe: one backup or one restore as a process of its own.
use rullst_core::db::backup::{SqliteBackupConfig, SqliteBackupManager, SqliteRestoreOptions};
use rullst_core::storage::Storage;
use std::path::Path;
use std::time::Duration;

fn manager(root: &str) -> SqliteBackupManager {
    SqliteBackupManager::new(
        Storage::local(format!("{root}/backups")),
        SqliteBackupConfig::new().with_staging_dir(format!("{root}/staging")),
    )
    .unwrap()
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args[0].as_str() {
        "backup" => {
            rullst_core::Orm::init(&format!("sqlite:{}", args[2])).await.unwrap();
            println!("{:?}", manager(&args[1]).backup_orm().await.unwrap());
        }
        "restore" => {
            let flags = args[3].clone();
            let has = |flag: &str| flags.split(',').any(|given| given == flag);
            let options = SqliteRestoreOptions::new()
                .with_overwrite_existing(has("overwrite"))
                .with_keep_previous_backup(has("keep"))
                .with_application_stopped(has("stopped"));
            let manager = manager(&args[1]);
            let cancel = std::env::var("CANCEL_FILE").ok();
            let cancelled = async {
                match &cancel {
                    None => std::future::pending::<()>().await,
                    Some(file) => {
                        while !Path::new(file).exists() {
                            tokio::time::sleep(Duration::from_millis(1)).await;
                        }
                    }
                }
            };
            let result = tokio::select! {
                biased;
                () = cancelled => None,
                result = manager.restore_latest(&args[2], &options) => Some(result),
            };
            match result {
                None => {
                    tokio::time::sleep(Duration::from_millis(400)).await;
                    println!("CANCELLED");
                }
                Some(Ok(report)) => println!(
                    "OK raw={} copy={:?}",
                    report.previous_backup_is_raw, report.previous_backup_path
                ),
                Some(Err(error)) => {
                    println!("ERR {error}");
                    std::process::exit(1);
                }
            }
        }
        other => panic!("{other}"),
    }
}
