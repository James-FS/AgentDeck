CREATE TABLE usage_sources(source_key TEXT PRIMARY KEY, instance_id TEXT NOT NULL);
CREATE TABLE usage_cursors(file_id TEXT PRIMARY KEY,source_key TEXT NOT NULL REFERENCES usage_sources, byte_offset INTEGER NOT NULL,last_size INTEGER NOT NULL,last_mtime INTEGER NOT NULL,generation INTEGER NOT NULL,checkpoint BLOB NOT NULL,revision INTEGER NOT NULL);
CREATE TABLE usage_baselines(file_id TEXT REFERENCES usage_cursors,session_id TEXT,model TEXT,counters TEXT NOT NULL,PRIMARY KEY(file_id,session_id,model));
CREATE TABLE usage_records(source_key TEXT NOT NULL REFERENCES usage_sources, record_key TEXT NOT NULL,session_id TEXT NOT NULL, occurred_at_ms INTEGER NOT NULL,model TEXT,project_id TEXT,account_id TEXT,semantics TEXT NOT NULL,
input_uncached INTEGER,output_total INTEGER,cache_read INTEGER,cache_write INTEGER,reasoning INTEGER,
request_duration_ms INTEGER,ttft_ms INTEGER,effective_ms INTEGER,speed_quality TEXT NOT NULL,
output_speed_tps REAL GENERATED ALWAYS AS (1000.0*output_total/effective_ms) VIRTUAL,
PRIMARY KEY(source_key,record_key));
CREATE INDEX usage_time ON usage_records(occurred_at_ms);
CREATE INDEX usage_session ON usage_records(source_key,session_id,occurred_at_ms);
CREATE VIEW usage_sessions AS SELECT source_key,session_id,min(occurred_at_ms) start_ms,max(occurred_at_ms) end_ms,group_concat(DISTINCT model) models,
CASE WHEN count(DISTINCT project_id)=1 AND count(project_id)=count(*) THEN min(project_id) END project_id,
CASE WHEN count(DISTINCT account_id)=1 AND count(account_id)=count(*) THEN min(account_id) END account_id
FROM usage_records GROUP BY source_key,session_id;
CREATE TABLE usage_exclusions(start_ms INTEGER NOT NULL,end_ms INTEGER NOT NULL,source_key TEXT,session_id TEXT);
CREATE TABLE quota_authorizations(instance_id TEXT PRIMARY KEY, authorized INTEGER NOT NULL);
CREATE TABLE quota_snapshots(instance_id TEXT NOT NULL,account_id TEXT NOT NULL,source TEXT NOT NULL,windows TEXT NOT NULL,fetched_at_ms INTEGER NOT NULL,expires_at_ms INTEGER,PRIMARY KEY(instance_id,account_id));
PRAGMA user_version=7;
