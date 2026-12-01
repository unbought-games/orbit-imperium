-- Separate the costly image from the writer's caption. A caption retry can
-- reopen the identical pixels without commissioning another illustration.
ALTER TABLE press_illustrations ADD COLUMN image_key text
    CHECK (image_key ~ '^press/illustrations/[0-9a-f]{64}\.webp$');
UPDATE press_illustrations SET image_key=asset_key, asset_key=NULL, alt=NULL,
    caption=NULL, available_at=now(), attempts=0, lease_token=NULL, last_failure=NULL
WHERE asset_key IS NOT NULL;
