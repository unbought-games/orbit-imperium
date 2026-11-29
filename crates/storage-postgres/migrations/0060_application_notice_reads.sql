-- Read status belongs to each reviewer for the lifetime of the pending application.
ALTER TABLE alliance_applications ADD COLUMN notice_read_by uuid[] NOT NULL DEFAULT '{}';
