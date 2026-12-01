-- A signed recipient can give the newspaper a copy of their depicted livery.
-- Store the immutable rendition selected at submission. A later equip, reset or
-- failed render cannot change this evidence. Keys never enter the desk payload.
CREATE TABLE press_shared_ship_appearances (
    source uuid NOT NULL REFERENCES press_records(id) ON DELETE CASCADE,
    ship text NOT NULL,
    role text NOT NULL CHECK (role IN ('Attacker','Defender','ContactLost')),
    quantity numeric(39,0) NOT NULL CHECK (quantity>0),
    source_account uuid NOT NULL,
    artifact uuid NOT NULL,
    variant integer NOT NULL CHECK (variant BETWEEN 0 AND 1023),
    PRIMARY KEY(source, ship, role)
);
