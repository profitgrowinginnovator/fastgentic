CREATE TABLE item(tenant TEXT,actor TEXT,sku TEXT,quantity INTEGER,PRIMARY KEY(tenant,actor,sku)) STRICT;
INSERT INTO item VALUES ('local','picker','A',17),('other','picker','A',71),('local','another','A',31);
PRAGMA user_version=1;
