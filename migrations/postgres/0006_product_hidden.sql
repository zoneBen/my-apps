-- Hidden products stay accessible via direct detail links but are excluded from home/search listings.
ALTER TABLE products ADD COLUMN hidden BOOLEAN NOT NULL DEFAULT FALSE;
CREATE INDEX idx_products_visibility ON products (status, hidden, published_at);
