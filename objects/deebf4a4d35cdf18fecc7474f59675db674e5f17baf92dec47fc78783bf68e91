WITH page AS (
  SELECT d.document_id, d.revision, d.title, d.id AS cursor
  FROM matter_assignment a
  JOIN matter_document_grant g
    ON g.tenant = a.tenant AND g.actor = a.actor AND g.case_id = a.case_id
  JOIN matter_document d
    ON d.case_id = g.case_id AND d.document_id = g.document_id AND d.revision = g.revision
  WHERE a.tenant = ?1 AND a.actor = ?2 AND a.case_id = ?3 AND d.id > ?4
  ORDER BY d.id
  LIMIT 9
), visible AS (
  SELECT * FROM page ORDER BY cursor LIMIT 8
)
SELECT (SELECT json_group_array(json_object(
  'document_id', document_id, 'revision', revision, 'title', title
)) FROM visible) AS documents,
CASE WHEN (SELECT count(*) FROM page) > 8
  THEN (SELECT max(cursor) FROM visible) ELSE 0 END AS next
