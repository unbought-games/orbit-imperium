-- Shell badge reads should skip already-read and archived circular deliveries.
CREATE INDEX circular_recipient_unread ON alliance_circular_recipients(player, circular)
WHERE read_at IS NULL AND hidden_at IS NULL;
