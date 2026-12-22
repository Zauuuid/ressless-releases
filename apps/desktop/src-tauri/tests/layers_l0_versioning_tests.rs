use desktop_lib::build_app_health;
use desktop_lib::infrastructure::database::Database;

#[test]
fn l0_app_health_exposes_independent_app_and_db_schema_versions() {
    let db = Database::open_in_memory().expect("open in-memory sqlite");
    let schema_ver = db.schema_version().expect("read PRAGMA user_version");
    assert_eq!(schema_ver, 4);

    let health = build_app_health(schema_ver);
    assert_eq!(health.app_name, "RessLess");
    assert_eq!(health.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(health.db_schema_version, 4);

    // Verify camelCase JSON contract expected by TypeScript AppHealth
    let json = serde_json::to_value(&health).expect("serialize AppHealth");
    assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(json["dbSchemaVersion"], 4);

    // Verify db_schema_version evolves independently of application version
    let future_health = build_app_health(5);
    assert_eq!(future_health.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(future_health.db_schema_version, 5);
}
