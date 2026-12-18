CREATE TABLE users (
  id BIGSERIAL PRIMARY KEY,
  email TEXT UNIQUE,
  display_name TEXT NOT NULL DEFAULT 'Me',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE categories (
  id SERIAL PRIMARY KEY,
  name TEXT NOT NULL UNIQUE,
  sort_order INT NOT NULL DEFAULT 0
);
CREATE TABLE habits (
  id BIGSERIAL PRIMARY KEY,
  user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  category_id INT NOT NULL REFERENCES categories(id),
  name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 60),
  priority SMALLINT NOT NULL DEFAULT 2 CHECK (priority BETWEEN 1 AND 3),
  schedule TEXT NOT NULL DEFAULT 'daily',
  start_date DATE NOT NULL DEFAULT CURRENT_DATE,
  end_date DATE,
  active BOOLEAN NOT NULL DEFAULT true,
  sort_order INT NOT NULL DEFAULT 0,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX habits_user_order_idx ON habits(user_id, sort_order);
CREATE TABLE habit_logs (
  id BIGSERIAL PRIMARY KEY,
  habit_id BIGINT NOT NULL REFERENCES habits(id) ON DELETE CASCADE,
  log_date DATE NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('done','na')),  -- no row = not done
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (habit_id, log_date)
);
CREATE INDEX habit_logs_date_idx ON habit_logs(log_date);
CREATE TABLE user_settings (
  user_id BIGINT PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  monthly_goal INT NOT NULL DEFAULT 80 CHECK (monthly_goal BETWEEN 1 AND 100),
  tz_offset_min INT NOT NULL DEFAULT 0   -- minutes from UTC, e.g. 420 for UTC+7
);

INSERT INTO users(id, display_name) VALUES (1, 'Me');
SELECT setval(pg_get_serial_sequence('users','id'), 1);
INSERT INTO user_settings(user_id) VALUES (1);
INSERT INTO categories(name, sort_order) VALUES
 ('Morning',1),('Afternoon',2),('Evening',3),('Health',4),('Learning',5),('Productivity',6),('Personal Development',7);
INSERT INTO habits(user_id, category_id, name, sort_order, start_date)
SELECT 1, c.id, v.n, v.o, date_trunc('month', now())::date
FROM (VALUES ('Wake up early','Morning',0),('Read a book','Personal Development',1),('Exercise','Health',2),
 ('Drink enough water','Health',3),('Learn programming','Learning',4),
 ('Work on personal projects','Productivity',5),('Sleep on time','Evening',6)) AS v(n,cat,o)
JOIN categories c ON c.name = v.cat;
