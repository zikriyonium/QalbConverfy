CREATE TABLE posts (
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  caption TEXT NOT NULL CHECK (char_length(caption) <= 2000),
  mime TEXT NOT NULL,
  photo BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON posts (user_id, id DESC);
CREATE TABLE follows (
  follower BIGINT REFERENCES users(id) ON DELETE CASCADE,
  followee BIGINT REFERENCES users(id) ON DELETE CASCADE,
  PRIMARY KEY (follower, followee), CHECK (follower <> followee)
);
CREATE TABLE likes (
  user_id BIGINT REFERENCES users(id) ON DELETE CASCADE,
  post_id BIGINT REFERENCES posts(id) ON DELETE CASCADE,
  PRIMARY KEY (user_id, post_id)
);
