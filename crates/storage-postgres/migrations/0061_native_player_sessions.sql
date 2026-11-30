-- A verified OIDC session starts pending, then a single PKCE exchange activates it.
-- The parent session owns the deadline, identity, revocation and membership lookup.
CREATE TABLE native_player_sessions (
    digest text PRIMARY KEY REFERENCES oidc_session(digest) ON DELETE CASCADE,
    code_digest text UNIQUE,
    code_challenge text,
    bearer_digest text UNIQUE,
    CHECK ((code_digest IS NOT NULL AND code_challenge IS NOT NULL AND bearer_digest IS NULL)
        OR (code_digest IS NULL AND code_challenge IS NULL AND bearer_digest IS NOT NULL))
);
