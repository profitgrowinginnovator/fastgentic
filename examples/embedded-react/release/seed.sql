CREATE TABLE device(node TEXT PRIMARY KEY, link TEXT NOT NULL, engineer TEXT NOT NULL);
INSERT INTO device VALUES('edge-a','down','field-tech');
PRAGMA user_version=1;
