-- Keep correction links derived from printed copy, including editions already in the archive.
CREATE INDEX press_clipping_corrections
    ON press_records (universe, epoch, (data #>> '{article,corrects}'), at_ms DESC, id)
    WHERE kind = 'Clipping' AND data #>> '{article,corrects}' IS NOT NULL;
