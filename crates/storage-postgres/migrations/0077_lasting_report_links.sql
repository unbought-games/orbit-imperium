-- Old epochs already have unavailable tokens. Do not republish those URLs when
-- removing the epoch boundary from the public reader.
DELETE FROM mission_report_shares AS share
USING mission_reports AS report, universes AS universe
WHERE share.report = report.id AND report.universe = universe.id
  AND share.epoch <> universe.epoch;

-- Keep the immutable observation while anyone is publishing it. Cleanup of
-- private recipient rows must never silently revoke an active public link.
ALTER TABLE mission_report_shares
    DROP CONSTRAINT mission_report_shares_report_recipient_fkey,
    ADD FOREIGN KEY (report, recipient)
        REFERENCES mission_report_recipients (report, recipient) ON DELETE RESTRICT;

CREATE INDEX mission_report_shares_by_recipient ON mission_report_shares (recipient, report);
