-- PostgreSQL initialization script
-- Creates product_table with sample data

DROP TABLE IF EXISTS product_table;

CREATE TABLE product_table (
    product_id SERIAL PRIMARY KEY,
    product_name VARCHAR(255),
    unit_price DECIMAL(10, 2),
    owner_id INTEGER,
    stock_qty INTEGER,
    category VARCHAR(100)
);

-- Insert sample data
INSERT INTO product_table (product_name, unit_price, owner_id, stock_qty, category) VALUES
('Laptop Pro 15', 299.99, 1, 50, 'Electronics'),
('Wireless Mouse', 149.99, 2, 100, 'Accessories'),
('USB-C Hub', 599.99, 1, 30, 'Accessories'),
('Mechanical Keyboard', 89.99, 3, 75, 'Accessories'),
('4K Monitor', 499.99, 2, 25, 'Electronics');