use crate::rewrite_rule::StorageRewriteAnalyzerRule;
use crate::schema_provider::ModelSchemaProvider;
use anyhow::Result;
use datafusion::catalog::SchemaProvider;
use datafusion::error::DataFusionError;
use datafusion::execution::context::SessionState;
use datafusion::execution::SessionStateBuilder;
use datafusion::optimizer::analyzer::Analyzer;
use datafusion_federation::FederatedQueryPlanner;
use std::sync::Arc;

/// Create a new session state with federation support and our custom rewrite rule
pub fn new_session_state_with_federation(
    schema_provider: Arc<ModelSchemaProvider>,
) -> Result<SessionState> {

    let optimizer_rules = datafusion_federation::default_optimizer_rules();

    let mut analyzer_rules = Analyzer::new().rules;

    // Add our storage rewrite rule
    analyzer_rules.push(Arc::new(StorageRewriteAnalyzerRule::new(
        schema_provider.clone(),
    )));

    // Build the session state with federation support
    let mut state = SessionStateBuilder::new()
        .with_default_features()
        .with_optimizer_rules(optimizer_rules)
        .with_analyzer_rules(analyzer_rules)
        .with_query_planner(Arc::new(FederatedQueryPlanner::new()))
        .build();

    // Register the ModelSchemaProvider as the default schema
    overwrite_default_schema(&mut state, schema_provider)?;

    Ok(state)
}

/// Overwrite the default schema with our ModelSchemaProvider
fn overwrite_default_schema(
    state: &mut SessionState,
    schema: Arc<dyn SchemaProvider>,
) -> Result<()> {
    let options = state.config_mut().options_mut();
    let default_catalog = options.catalog.default_catalog.clone();
    let default_schema = options.catalog.default_schema.clone();

    let catalog = state
        .catalog_list()
        .catalog(default_catalog.as_str())
        .ok_or_else(|| DataFusionError::Configuration("default catalog not set".into()))?;

    catalog.register_schema(default_schema.as_str(), schema)?;
    Ok(())
}
