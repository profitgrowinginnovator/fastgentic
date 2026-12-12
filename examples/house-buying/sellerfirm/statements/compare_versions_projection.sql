SELECT a.document,a.version AS original_version,b.version AS reviewed_version,a.digest AS original,b.digest AS reviewed,a.digest<>b.digest AS changed
FROM artifact a JOIN artifact b USING(case_id,document) WHERE a.case_id=?1 AND a.document=?2 AND a.version=?3 AND b.version=?4
