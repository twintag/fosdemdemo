use crate::db::DbConnectionPools;
use crate::model::{ModelRef, ObjectRef};
use async_trait::async_trait;
use datafusion::arrow::datatypes::SchemaRef;
use datafusion::catalog::{SchemaProvider, Session};
use datafusion::datasource::TableProvider;
use datafusion::error::{DataFusionError, Result};
use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

/// Schema provider that bridges the Model (API layer) to the storage layer
#[derive(Debug, Clone)]
pub struct ModelSchemaProvider {
    model: ModelRef,
    connection_pools: DbConnectionPools,
    table_providers: HashMap<String, Arc<ModelTableProvider>>,
}

impl ModelSchemaProvider {
    pub async fn new(model: ModelRef, connection_pools: DbConnectionPools) -> anyhow::Result<Arc<Self>> {
        let mut table_providers = HashMap::new();

        // Create table providers for each object in the model
        for object in model.objects() {
            let provider = Arc::new(ModelTableProvider::new(
                object.clone(),
                connection_pools.clone(),
            ));

            table_providers.insert(object.api_name.clone(), provider);
        }

        Ok(Arc::new(Self {
            model,
            connection_pools,
            table_providers,
        }))
    }

    /// Get the underlying model
    pub fn model(&self) -> ModelRef {
        self.model.clone()
    }

    /// Get object by API name
    pub fn get_object(&self, api_name: &str) -> Result<ObjectRef> {
        self.model
            .object(api_name)
            .ok_or_else(|| DataFusionError::Plan(format!("Object not found: {}", api_name)))
    }

    /// Get model table provider by API name
    pub fn model_table(&self, api_name: &str) -> Result<Arc<ModelTableProvider>> {
        self.table_providers
            .get(api_name)
            .cloned()
            .ok_or_else(|| DataFusionError::Plan(format!("Table not found: {}", api_name)))
    }

    /// Get connection pools
    pub fn connection_pools(&self) -> &DbConnectionPools {
        &self.connection_pools
    }
}

#[async_trait]
impl SchemaProvider for ModelSchemaProvider {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn table_names(&self) -> Vec<String> {
        self.table_providers.keys().cloned().collect()
    }

    async fn table(&self, name: &str) -> Result<Option<Arc<dyn TableProvider>>> {
        Ok(self.table_providers.get(name).map(|p| p.clone() as Arc<dyn TableProvider>))
    }

    fn table_exist(&self, name: &str) -> bool {
        self.table_providers.contains_key(name)
    }
}

/// Table provider that wraps an Object and provides both API and storage views
#[derive(Debug, Clone)]
pub struct ModelTableProvider {
    object: ObjectRef,
    connection_pools: DbConnectionPools,
}

impl ModelTableProvider {
    pub fn new(object: ObjectRef, connection_pools: DbConnectionPools) -> Self {
        Self {
            object,
            connection_pools,
        }
    }

    /// Get the object this provider represents
    pub fn object(&self) -> ObjectRef {
        self.object.clone()
    }

    /// Get the storage table provider (actual database table with storage schema)
    pub fn storage_table_provider(&self) -> anyhow::Result<Arc<dyn TableProvider>> {
        let storage_schema = self.object.storage_schema();
        let table_provider = self
            .connection_pools
            .table_provider_with_schema(
                Arc::new(storage_schema),
                self.object.storage_table_name.clone(),
                self.object.storage_location.clone(),
            )?;

        Ok(table_provider)
    }
}

#[async_trait]
impl TableProvider for ModelTableProvider {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn schema(&self) -> SchemaRef {
        // Return the API schema (what users see)
        Arc::new(self.object.api_schema())
    }

    async fn scan(
        &self,
        _state: &dyn Session,
        _projection: Option<&Vec<usize>>,
        _filters: &[datafusion::prelude::Expr],
        _limit: Option<usize>,
    ) -> Result<Arc<dyn datafusion::physical_plan::ExecutionPlan>> {
        // This is the API-level table provider
        // In practice, the rewrite rule will replace this with the storage provider
        // For now, we'll return an error to indicate this should be rewritten
        Err(DataFusionError::Plan(format!(
            "Table {} needs to be rewritten by StorageRewriteAnalyzerRule",
            self.object.api_name
        )))
    }

    fn table_type(&self) -> datafusion::datasource::TableType {
        datafusion::datasource::TableType::Base
    }
}
