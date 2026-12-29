ALTER TABLE tasks ADD COLUMN reminder TEXT;

CREATE TABLE IF NOT EXISTS task_reminder_log (
    task_id    INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    plan_date  TEXT    NOT NULL,
    remind_at  TEXT    NOT NULL,
    fired_at   TEXT    NOT NULL,
    PRIMARY KEY (task_id, plan_date, remind_at)
);

CREATE TABLE IF NOT EXISTS task_reminder_snooze (
    task_id      INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    plan_date    TEXT    NOT NULL,
    snooze_until TEXT    NOT NULL,
    PRIMARY KEY (task_id, plan_date)
);
