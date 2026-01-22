use std::sync::Arc;

use datafusion::{
    common::{tree_node::Transformed, tree_node::TreeNode, Column, Result, TableReference},
    config::ConfigOptions,
    datasource::DefaultTableSource,
    logical_expr::{Expr, LogicalPlan, TableScan},
    optimizer::analyzer::AnalyzerRule,
    sql::unparser::plan_to_sql,
};

use crate::schema_provider::ModelSchemaProvider;

/// Storage rewrite analyzer rule that transforms API names to storage names
/// This queries the ModelSchemaProvider to get the Object metadata and perform rewrites
#[derive(Debug)]
pub struct StorageRewriteAnalyzerRule {
    schema_provider: Arc<ModelSchemaProvider>,
}

impl StorageRewriteAnalyzerRule {
    pub fn new(schema_provider: Arc<ModelSchemaProvider>) -> Self {
        Self { schema_provider }
    }

    /// Rewrite a table scan from API to storage
    fn rewrite_table_scan(&self, table_scan: &TableScan) -> Result<LogicalPlan> {
        let api_table_name = table_scan.table_name.table();

        let object = match self.schema_provider.get_object(api_table_name) {
            Ok(obj) => obj,
            Err(_) => {
                return Ok(LogicalPlan::TableScan(table_scan.clone()));
            }
        };

        let model_table_provider = self.schema_provider.model_table(api_table_name)?;

        let storage_provider = model_table_provider.storage_table_provider().map_err(|e| {
            datafusion::error::DataFusionError::Plan(format!(
                "Failed to get storage provider: {}",
                e
            ))
        })?;

        let storage_table_ref = TableReference::bare(object.storage_table_name.clone());

        let new_scan = TableScan::try_new(
            storage_table_ref,
            Arc::new(DefaultTableSource::new(storage_provider)),
            table_scan.projection.clone(),
            table_scan.filters.clone(),
            table_scan.fetch,
        )?;

        Ok(LogicalPlan::TableScan(new_scan))
    }

    /// Rewrite a logical plan recursively
    fn rewrite_plan(&self, plan: LogicalPlan) -> Result<LogicalPlan> {
        match plan {
            LogicalPlan::TableScan(ref table_scan) => self.rewrite_table_scan(table_scan),
            LogicalPlan::Projection(mut projection) => {
                // Rewrite expressions in projection
                projection.expr = projection
                    .expr
                    .into_iter()
                    .map(|expr| self.rewrite_expr(expr))
                    .collect::<Result<Vec<_>>>()?;

                // Recursively rewrite input
                let input = Arc::new(self.rewrite_plan((*projection.input).clone())?);
                projection.input = input;

                Ok(LogicalPlan::Projection(projection))
            }
            LogicalPlan::Filter(mut filter) => {
                // Rewrite filter expression
                filter.predicate = self.rewrite_expr(filter.predicate)?;

                // Recursively rewrite input
                let input = Arc::new(self.rewrite_plan((*filter.input).clone())?);
                filter.input = input;

                Ok(LogicalPlan::Filter(filter))
            }
            LogicalPlan::Join(mut join) => {
                // Rewrite join conditions
                join.on = join
                    .on
                    .into_iter()
                    .map(|(left, right)| Ok((self.rewrite_expr(left)?, self.rewrite_expr(right)?)))
                    .collect::<Result<Vec<_>>>()?;

                if let Some(filter) = join.filter {
                    join.filter = Some(self.rewrite_expr(filter)?);
                }

                // Recursively rewrite inputs
                let left = Arc::new(self.rewrite_plan((*join.left).clone())?);
                let right = Arc::new(self.rewrite_plan((*join.right).clone())?);
                join.left = left;
                join.right = right;

                Ok(LogicalPlan::Join(join))
            }
            // For other plan types, recursively rewrite children
            _ => {
                let inputs = plan.inputs();
                if inputs.is_empty() {
                    Ok(plan)
                } else {
                    let new_inputs = inputs
                        .into_iter()
                        .map(|input| self.rewrite_plan((*input).clone()))
                        .collect::<Result<Vec<_>>>()?;

                    plan.with_new_exprs(plan.expressions(), new_inputs)
                }
            }
        }
    }

    /// Rewrite expressions to map API column names to storage column names
    fn rewrite_expr(&self, expr: Expr) -> Result<Expr> {
        match expr {
            Expr::Column(col) => {
                // Try to find which object this column belongs to
                // We need the table qualifier to know which object to query
                if let Some(ref relation) = col.relation {
                    let table_name = relation.table();

                    // Get the object from schema provider
                    if let Ok(object) = self.schema_provider.get_object(table_name) {
                        // Map API column name to storage column name
                        if let Some(storage_col_name) = object.map_api_to_storage(col.name()) {
                            // Create new column with storage name
                            let storage_table_ref =
                                TableReference::bare(object.storage_table_name.clone());
                            let new_col = Column::new(Some(storage_table_ref), storage_col_name);
                            return Ok(Expr::Column(new_col));
                        }
                    }
                }

                // If we can't map it, return as-is
                Ok(Expr::Column(col))
            }
            Expr::Alias(alias) => {
                let rewritten_expr = self.rewrite_expr(*alias.expr)?;
                Ok(Expr::Alias(datafusion::logical_expr::expr::Alias::new(
                    rewritten_expr,
                    alias.relation,
                    alias.name,
                )))
            }
            Expr::BinaryExpr(binary) => {
                let left = self.rewrite_expr(*binary.left)?;
                let right = self.rewrite_expr(*binary.right)?;
                Ok(Expr::BinaryExpr(datafusion::logical_expr::BinaryExpr {
                    left: Box::new(left),
                    op: binary.op,
                    right: Box::new(right),
                }))
            }
            Expr::ScalarFunction(mut func) => {
                func.args = func
                    .args
                    .into_iter()
                    .map(|arg| self.rewrite_expr(arg))
                    .collect::<Result<Vec<_>>>()?;
                Ok(Expr::ScalarFunction(func))
            }
            Expr::Cast(cast) => {
                let rewritten_expr = self.rewrite_expr(*cast.expr)?;
                Ok(Expr::Cast(datafusion::logical_expr::Cast {
                    expr: Box::new(rewritten_expr),
                    data_type: cast.data_type,
                }))
            }
            // For other expression types, return as-is
            _ => Ok(expr),
        }
    }
}

impl AnalyzerRule for StorageRewriteAnalyzerRule {
    fn name(&self) -> &str {
        "StorageRewriteAnalyzerRule"
    }

    fn analyze(&self, plan: LogicalPlan, _config: &ConfigOptions) -> Result<LogicalPlan> {
        let mut plan = self.rewrite_plan(plan)?;

        plan = plan
            .transform(|p| Ok(Transformed::yes(p.recompute_schema()?)))
            .map(|d| d.data)
            .expect("Recompute schema");

        println!("PLAN DISPLAY: {}", plan.display_indent());
        println!("PLAN TO SQL: {:?}", plan_to_sql(&plan)?.to_string());
        Ok(plan)
    }
}
