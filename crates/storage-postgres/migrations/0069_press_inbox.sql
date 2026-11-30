-- A press notice is one mailbox delivery. Archiving changes the recipient's
-- view while the interview, its replies, and the published clipping remain intact.
ALTER TABLE press_notices ADD COLUMN archived_at bigint;
CREATE INDEX press_notice_folder ON press_notices(universe,epoch,player,(archived_at IS NOT NULL),sequence DESC);
CREATE INDEX press_notice_active_unread ON press_notices(universe,epoch,player,sequence DESC)
    WHERE read_at IS NULL AND archived_at IS NULL;
