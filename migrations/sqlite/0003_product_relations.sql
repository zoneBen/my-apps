-- Many-to-many related products (symmetric: both directions are stored).
CREATE TABLE product_relations (
    product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    related_product_id TEXT NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    created_at BIGINT NOT NULL,
    PRIMARY KEY (product_id, related_product_id),
    CHECK (product_id <> related_product_id)
);
CREATE INDEX idx_product_relations_related ON product_relations (related_product_id);
