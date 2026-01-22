use anyhow::Result;
use datafusion::prelude::*;
use datafusion_flight_sql_server::service::FlightSqlService;
use datafusion_table_providers::sql::db_connection_pool::{
    mysqlpool::MySQLConnectionPool, postgrespool::PostgresConnectionPool,
    sqlitepool::SqliteConnectionPoolFactory,
};
use datafusion_table_providers::util::secrets::to_secret_map;
use dotenv::dotenv;
use fosdemdemo::{create_demo_model, new_session_state_with_federation, DbConnectionPool, DbConnectionPools, ModelSchemaProvider};
use std::collections::HashMap;
use std::env;
use std::sync::Arc;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize environment variables and logging
    dotenv().ok();
    env_logger::init();

    log::info!("Starting Federation-Enabled Flight SQL Server");

    // Step 1: Create database connection pools
    let mut connection_pools = DbConnectionPools::new();

    // MySQL connection
    if let Ok(mysql_conn_str) = env::var("MYSQL_CONNECTION_STRING") {
        let mysql_params = to_secret_map(HashMap::from([
            ("connection_string".to_string(), mysql_conn_str),
            ("sslmode".to_string(), "disabled".to_string()),
        ]));

        match MySQLConnectionPool::new(mysql_params).await {
            Ok(pool) => {
                connection_pools.add_pool("mysql".to_string(), DbConnectionPool::MySql(Arc::new(pool)));
                log::info!("MySQL connection pool created");
            }
            Err(e) => {
                log::warn!("Could not create MySQL connection pool: {}", e);
            }
        }
    } else {
        log::warn!("MYSQL_CONNECTION_STRING not set, skipping MySQL");
    }

    // PostgreSQL connection
    let postgres_params = to_secret_map(HashMap::from([
        (
            "host".to_string(),
            env::var("POSTGRES_HOST").unwrap_or_else(|_| "localhost".to_string()),
        ),
        (
            "user".to_string(),
            env::var("POSTGRES_USER").unwrap_or_else(|_| "postgres".to_string()),
        ),
        (
            "db".to_string(),
            env::var("POSTGRES_DB").unwrap_or_else(|_| "demo".to_string()),
        ),
        (
            "pass".to_string(),
            env::var("POSTGRES_PASSWORD").unwrap_or_else(|_| "password".to_string()),
        ),
        (
            "port".to_string(),
            env::var("POSTGRES_PORT").unwrap_or_else(|_| "5432".to_string()),
        ),
        ("sslmode".to_string(), "disable".to_string()),
    ]));

    match PostgresConnectionPool::new(postgres_params).await {
        Ok(pool) => {
            connection_pools.add_pool("postgres".to_string(), DbConnectionPool::Postgres(Arc::new(pool)));
            log::info!("PostgreSQL connection pool created");
        }
        Err(e) => {
            log::warn!("Could not create PostgreSQL connection pool: {}", e);
        }
    }

    // SQLite connection
    let sqlite_path = env::var("SQLITE_PATH").unwrap_or_else(|_| "demo.db".to_string());

    match SqliteConnectionPoolFactory::new(&sqlite_path, datafusion_table_providers::sql::db_connection_pool::Mode::File, Duration::from_millis(5000))
        .build()
        .await
    {
        Ok(pool) => {
            connection_pools.add_pool("sqlite".to_string(), DbConnectionPool::Sqlite(Arc::new(pool)));
            log::info!("SQLite connection pool created for {}", sqlite_path);
        }
        Err(e) => {
            log::warn!("Could not create SQLite connection pool: {}", e);
        }
    }

    // Step 2: Create the demo model with API->storage name mappings
    let model = create_demo_model();
    log::info!("Created demo model with {} objects", model.objects().len());

    // Step 3: Create the ModelSchemaProvider
    let schema_provider = ModelSchemaProvider::new(model.clone(), connection_pools.clone()).await?;
    log::info!("Created ModelSchemaProvider");

    // Step 4: Create session state with federation and our rewrite rule
    let state = new_session_state_with_federation(schema_provider.clone())?;
    let ctx = SessionContext::new_with_state(state);

    // Log available tables
    log::info!("Available tables (API names):");
    for object in model.objects() {
        log::info!(
            "  - {} → {} ({})",
            object.api_name,
            object.storage_table_name,
            object.storage_location
        );
    }

    // Step 5: Start the Flight SQL server
    let addr = env::var("FLIGHT_SQL_ADDR").unwrap_or_else(|_| "0.0.0.0:50051".to_string());
    log::info!("Starting Flight SQL server on {}", addr);
    log::info!("Query using API names (users, products, orders)");
    log::info!("Columns will be automatically mapped:");
    log::info!("  - userId → user_id");
    log::info!("  - firstName → first_name");
    log::info!("  - productName → product_name");
    log::info!("  - etc.");

    FlightSqlService::new(ctx.state())
        .serve(addr)
        .await
        .map_err(|e| anyhow::anyhow!("Flight SQL server error: {}", e))?;

    Ok(())
}