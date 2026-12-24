pub mod m20260601000000_create_users_table;
pub mod plugin;

/// Ours.
pub fn get_migrations() -> Vec<Box<dyn rullst::db::schema::Migration>> {
    let mut all: Vec<Box<dyn rullst::db::schema::Migration>> =
        vec![
            Box::new(m20260601000000_create_users_table::MigrationImpl), // first
        ];
    all.extend(plugin::migrations());
    all
}
