-- Immutable identities survive later loss of a body or dissolution of the alliance.
CREATE TABLE s001_opening_bell (
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    recruiter uuid NOT NULL,
    alliance uuid NOT NULL,
    vigil uuid NOT NULL,
    bell uuid NOT NULL,
    tern_origin uuid NOT NULL,
    port uuid NOT NULL,
    port_owner uuid NOT NULL,
    coordinates jsonb NOT NULL,
    stage text NOT NULL DEFAULT 'signal' CHECK (stage IN ('signal','launch','scan','broadcast','dock','complete','silent')),
    signal_sent boolean NOT NULL DEFAULT false,
    taunt_sent boolean NOT NULL DEFAULT false,
    docking_sent boolean NOT NULL DEFAULT false,
    fleet uuid,
    scan_report uuid,
    observed_count bigint,
    arrival_at bigint,
    docked_at bigint,
    PRIMARY KEY (universe, epoch)
);

-- Persist the first accepted quote and command identity before calling admission.
CREATE TABLE s001_bell_orders (
    universe uuid NOT NULL, epoch uuid NOT NULL, source uuid NOT NULL,
    role text NOT NULL, intent jsonb NOT NULL, envelope jsonb NOT NULL,
    PRIMARY KEY (universe,epoch,source),
    FOREIGN KEY (universe,epoch,role) REFERENCES s001_opening_actors ON DELETE CASCADE
);

-- Multiple observations of the same homecoming must not send a second warning or fleet.
CREATE TABLE s001_bell_returns (
    universe uuid NOT NULL, epoch uuid NOT NULL, player uuid NOT NULL, planet uuid NOT NULL,
    return_at bigint NOT NULL, report uuid NOT NULL, launch_source uuid NOT NULL UNIQUE,
    warning uuid, launch_at bigint, fleet uuid,
    state text NOT NULL CHECK(state IN ('observed','waiting','launched','passed')),
    PRIMARY KEY(universe,epoch,player,planet,return_at),
    FOREIGN KEY(universe,epoch) REFERENCES s001_opening_bell ON DELETE CASCADE
);

-- A nominated scan resumes after an operator or worker restart.
CREATE TABLE s001_bell_watches (
    universe uuid NOT NULL, epoch uuid NOT NULL, source uuid NOT NULL,
    planet uuid NOT NULL, done boolean NOT NULL DEFAULT false,
    PRIMARY KEY(universe,epoch,source),
    FOREIGN KEY(universe,epoch) REFERENCES s001_opening_bell ON DELETE CASCADE
);
