CREATE TABLE IF NOT EXISTS artist_albums (
    artist_id TEXT NOT NULL REFERENCES artists(id),
    album_id TEXT NOT NULL REFERENCES albums(id),
    artist_order_idx INTEGER NOT NULL,
    PRIMARY KEY (artist_id, album_id)
);
