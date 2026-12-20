-- Category tree support (unlimited nesting).
ALTER TABLE categories ADD COLUMN parent_id TEXT REFERENCES categories(id) ON DELETE SET NULL;
CREATE INDEX idx_categories_parent ON categories (parent_id);
