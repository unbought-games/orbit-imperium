-- A full, incompressible section label can exceed PostgreSQL's btree key
-- size. Index a fixed-width digest, then compare the original normalized label.
DROP INDEX press_clippings_section_archive;
CREATE INDEX press_clippings_section_archive ON press_records
    (universe, md5(press_section_key(data #>> '{article,section}')), at_ms DESC, id DESC)
    WHERE kind = 'Clipping';
