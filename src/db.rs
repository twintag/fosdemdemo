use anyhow::Result;
use datafusion::arrow::datatypes::SchemaRef;
use datafusion::datasource::TableProvider;
use datafusion::sql::unparser::dialect;
use datafusion::sql::TableReference;
use datafusion_table_providers::sql::db_connection_pool::{
    mysqlpool::MySQLConnectionPool, postgrespool::PostgresConnectionPool,
    sqlitepool::SqliteConnectionPool, DbConnectionPool as DynDbConnectionPool,
};
use datafusion_table_providers::sql::sql_provider_datafusion::SqlTable;
use mysql_async::Conn as MySqlDBConnection;
use postgres_native_tls::MakeTlsConnector;
use std::collections::HashMap;
use std::sync::Arc;
use tokio_rusqlite::Connection as SqliteDBConnection;

type DynSqliteConnectionPool = dyn DynDbConnectionPool<SqliteDBConnection, &'static (dyn tokio_rusqlite::ToSql + Sync)>
    + Send
    + Sync;
type DynMySqlConnectionPool = dyn DynDbConnectionPool<MySqlDBConnection, &'static (dyn mysql_async::prelude::ToValue + Sync)>
    + Send
    + Sync;

// PostgreSQL uses bb8 pooled connections
type PostgresConnection =
    bb8::PooledConnection<'static, bb8_postgres::PostgresConnectionManager<MakeTlsConnector>>;
type DynPostgresConnectionPool = dyn DynDbConnectionPool<PostgresConnection, &'static (dyn tokio_postgres::types::ToSql + Sync)>
    + Send
    + Sync;

/// Enum representing different database connection pools
#[derive(Clone, Debug)]
pub enum DbConnectionPool {
    Sqlite(Arc<SqliteConnectionPool>),
    MySql(Arc<MySQLConnectionPool>),
    Postgres(Arc<PostgresConnectionPool>),
}

impl DbConnectionPool {
    /// Create a table provider with a specific schema
    pub fn table_provider_with_schema(
        &self,
        schema: SchemaRef,
        table_ref: impl Into<TableReference>,
    ) -> Result<Arc<dyn TableProvider + 'static>> {
        match self {
            DbConnectionPool::MySql(pool) => {
                let dyn_pool: Arc<DynMySqlConnectionPool> = pool.clone();
                let table_provider = Arc::new(
                    Arc::new(
                        SqlTable::new_with_schema("mysql", &dyn_pool, schema, table_ref)
                            .with_dialect(Arc::new(dialect::MySqlDialect {})),
                    )
                    .create_federated_table_provider()?,
                );
                Ok(table_provider)
            }
            DbConnectionPool::Postgres(pool) => {
                todo!()
                // let dyn_pool = pool.clone() as Arc<DynPostgresConnectionPool>;
                // let table_provider = Arc::new(
                //     Arc::new(
                //         SqlTable::new_with_schema("postgres", &dyn_pool, schema, table_ref)
                //             .with_dialect(Arc::new(dialect::PostgreSqlDialect {})),
                //     )
                //     .create_federated_table_provider()?,
                // );
                // Ok(table_provider)
            }
            DbConnectionPool::Sqlite(pool) => {
                let dyn_pool = pool.clone() as Arc<DynSqliteConnectionPool>;
                let table_provider = Arc::new(
                    SqlTable::new_with_schema("sqlite", &dyn_pool, schema, table_ref)
                        .with_dialect(Arc::new(dialect::SqliteDialect {})),
                );

                Ok(table_provider)
            }
        }
    }

    /// Create a table provider by inferring schema from the database
    pub async fn table_provider(
        &self,
        table_ref: impl Into<TableReference>,
    ) -> Result<Arc<dyn TableProvider + 'static>> {
        match self {
            DbConnectionPool::MySql(pool) => {
                let dyn_pool: Arc<DynMySqlConnectionPool> = pool.clone();
                let table_provider = Arc::new(
                    Arc::new(
                        SqlTable::new("mysql", &dyn_pool, table_ref)
                            .await?
                            .with_dialect(Arc::new(dialect::MySqlDialect {})),
                    )
                    .create_federated_table_provider()?,
                );
                Ok(table_provider)
            }
            DbConnectionPool::Postgres(pool) => {
                todo!();
                // let dyn_pool = pool.clone() as Arc<DynPostgresConnectionPool>;
                // let table_provider = Arc::new(
                //     Arc::new(
                //         SqlTable::new("postgres", &dyn_pool, table_ref)
                //             .await?
                //             .with_dialect(Arc::new(dialect::PostgreSqlDialect {})),
                //     )
                //     .create_federated_table_provider()?,
                // );
                // Ok(table_provider)
            }
            DbConnectionPool::Sqlite(pool) => {
                let dyn_pool = pool.clone() as Arc<DynSqliteConnectionPool>;
                let table_provider = Arc::new(
                    SqlTable::new("sqlite", &dyn_pool, table_ref)
                        .await?
                        .with_dialect(Arc::new(dialect::SqliteDialect {})),
                );

                Ok(table_provider)
            }
        }
    }
}

/// Collection of database connection pools
#[derive(Clone, Default, Debug)]
pub struct DbConnectionPools {
    pools: HashMap<String, DbConnectionPool>,
}

impl DbConnectionPools {
    pub fn new() -> Self {
        Self {
            pools: HashMap::new(),
        }
    }

    pub fn add_pool(&mut self, location: String, pool: DbConnectionPool) {
        self.pools.insert(location, pool);
    }

    pub fn get_pool(&self, location: &str) -> Option<&DbConnectionPool> {
        self.pools.get(location)
    }

    pub fn table_provider_with_schema(
        &self,
        schema: SchemaRef,
        table_ref: impl Into<TableReference>,
        location: String,
    ) -> Result<Arc<dyn TableProvider + 'static>> {
        let pool = self
            .get_pool(&location)
            .ok_or_else(|| anyhow::anyhow!("Database connection pool not found: {}", location))?;

        pool.table_provider_with_schema(schema, table_ref)
    }

    pub async fn table_provider(
        &self,
        table_ref: impl Into<TableReference>,
        location: String,
    ) -> Result<Arc<dyn TableProvider + 'static>> {
        let pool = self
            .get_pool(&location)
            .ok_or_else(|| anyhow::anyhow!("Database connection pool not found: {}", location))?;

        pool.table_provider(table_ref).await
    }
}

