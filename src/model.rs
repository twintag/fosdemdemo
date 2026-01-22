use datafusion::arrow::datatypes::{DataType, Field, Schema};
use datafusion::common::{DFSchema, DFSchemaRef};
use datafusion::sql::TableReference;
use std::collections::HashMap;
use std::sync::Arc;

pub type ModelRef = Arc<Model>;
pub type ObjectRef = Arc<Object>;
pub type AttributeRef = Arc<Attribute>;

#[derive(Debug, Clone)]
pub struct Model {
    pub objects: HashMap<String, ObjectRef>,
}

impl Model {
    pub fn new() -> Self {
        Self {
            objects: HashMap::new(),
        }
    }

    pub fn add_object(&mut self, object: ObjectRef) {
        self.objects.insert(object.api_name.clone(), object);
    }

    pub fn object(&self, api_name: &str) -> Option<ObjectRef> {
        self.objects.get(api_name).cloned()
    }

    pub fn objects(&self) -> Vec<ObjectRef> {
        self.objects.values().cloned().collect()
    }
}

impl Default for Model {
    fn default() -> Self {
        Self::new()
    }
}

/// Represents a table/object in the model
#[derive(Debug, Clone)]
pub struct Object {
    /// API name (what users query)
    pub api_name: String,

    /// Storage table name (actual database table)
    pub storage_table_name: String,

    /// Storage location (which database)
    pub storage_location: String,

    /// Attributes (columns)
    pub attributes: Vec<AttributeRef>,
}

impl Object {
    pub fn new(api_name: String, storage_table_name: String, storage_location: String) -> Self {
        Self {
            api_name,
            storage_table_name,
            storage_location,
            attributes: Vec::new(),
        }
    }

    pub fn add_attribute(&mut self, attribute: AttributeRef) {
        self.attributes.push(attribute);
    }

    pub fn attribute(&self, api_name: &str) -> Option<AttributeRef> {
        self.attributes
            .iter()
            .find(|a| a.api_name == api_name)
            .cloned()
    }

    /// Get the API schema (what users see)
    pub fn api_schema(&self) -> Schema {
        let fields: Vec<Field> = self
            .attributes
            .iter()
            .map(|attr| Field::new(&attr.api_name, attr.data_type.clone(), attr.nullable))
            .collect();

        Schema::new(fields)
    }

    /// Get the storage schema (actual database schema)
    pub fn storage_schema(&self) -> Schema {
        let fields: Vec<Field> = self
            .attributes
            .iter()
            .map(|attr| Field::new(&attr.storage_name, attr.data_type.clone(), attr.nullable))
            .collect();

        Schema::new(fields)
    }

    /// Get DataFusion schema with table qualifiers for API layer
    pub fn api_df_schema(&self) -> anyhow::Result<DFSchemaRef> {
        let inner = Arc::new(self.api_schema());
        let field_qualifiers = vec![
            Some(TableReference::bare(self.api_name.clone()));
            inner.fields.len()
        ];
        let df_schema = Arc::new(DFSchema::from_field_specific_qualified_schema(
            field_qualifiers,
            &inner,
        )?);
        Ok(df_schema)
    }

    /// Get DataFusion schema with table qualifiers for storage layer
    pub fn storage_df_schema(&self) -> anyhow::Result<DFSchemaRef> {
        let inner = Arc::new(self.storage_schema());
        let field_qualifiers = vec![
            Some(TableReference::bare(self.storage_table_name.clone()));
            inner.fields.len()
        ];
        let df_schema = Arc::new(DFSchema::from_field_specific_qualified_schema(
            field_qualifiers,
            &inner,
        )?);
        Ok(df_schema)
    }

    /// Map an API column name to storage column name
    pub fn map_api_to_storage(&self, api_name: &str) -> Option<String> {
        self.attribute(api_name).map(|attr| attr.storage_name.clone())
    }
}

/// Represents a column/attribute in an object
#[derive(Debug, Clone)]
pub struct Attribute {
    /// API name (what users use)
    pub api_name: String,

    /// Storage name (actual column in database)
    pub storage_name: String,

    /// Data type
    pub data_type: DataType,

    /// Whether the column is nullable
    pub nullable: bool,
}

impl Attribute {
    pub fn new(api_name: String, storage_name: String, data_type: DataType, nullable: bool) -> AttributeRef {
        Arc::new(Self {
            api_name,
            storage_name,
            data_type,
            nullable,
        })
    }
}

/// Helper to create a sample model for demonstration
pub fn create_demo_model() -> ModelRef {
    let mut model = Model::new();

    // Users object (MySQL)
    let mut users = Object::new(
        "users".to_string(),
        "user_table".to_string(),
        "mysql".to_string(),
    );
    users.add_attribute(Attribute::new(
        "userId".to_string(),
        "user_id".to_string(),
        DataType::Int32,
        false,
    ));
    users.add_attribute(Attribute::new(
        "firstName".to_string(),
        "first_name".to_string(),
        DataType::Utf8,
        true,
    ));
    users.add_attribute(Attribute::new(
        "lastName".to_string(),
        "last_name".to_string(),
        DataType::Utf8,
        true,
    ));
    users.add_attribute(Attribute::new(
        "email".to_string(),
        "email_address".to_string(),
        DataType::Utf8,
        true,
    ));

    // Products object (PostgreSQL)
    let mut products = Object::new(
        "products".to_string(),
        "product_table".to_string(),
        "postgres".to_string(),
    );
    products.add_attribute(Attribute::new(
        "productId".to_string(),
        "product_id".to_string(),
        DataType::Int32,
        false,
    ));
    products.add_attribute(Attribute::new(
        "productName".to_string(),
        "product_name".to_string(),
        DataType::Utf8,
        true,
    ));
    products.add_attribute(Attribute::new(
        "price".to_string(),
        "unit_price".to_string(),
        DataType::Float64,
        true,
    ));
    products.add_attribute(Attribute::new(
        "ownerId".to_string(),
        "owner_id".to_string(),
        DataType::Int32,
        true,
    ));

    // Orders object (SQLite)
    let mut orders = Object::new(
        "orders".to_string(),
        "order_table".to_string(),
        "sqlite".to_string(),
    );
    orders.add_attribute(Attribute::new(
        "orderId".to_string(),
        "order_id".to_string(),
        DataType::Int32,
        false,
    ));
    orders.add_attribute(Attribute::new(
        "userId".to_string(),
        "user_id".to_string(),
        DataType::Int32,
        true,
    ));
    orders.add_attribute(Attribute::new(
        "productId".to_string(),
        "product_id".to_string(),
        DataType::Int32,
        true,
    ));
    orders.add_attribute(Attribute::new(
        "totalAmount".to_string(),
        "total_amount".to_string(),
        DataType::Float64,
        true,
    ));
    orders.add_attribute(Attribute::new(
        "orderDate".to_string(),
        "order_date".to_string(),
        DataType::Utf8,
        true,
    ));

    model.add_object(Arc::new(users));
    model.add_object(Arc::new(products));
    model.add_object(Arc::new(orders));

    Arc::new(model)
}
