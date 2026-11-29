//! Direct libsql connections over HTTPS (the Hrana pipeline protocol) with interactive
//! transactions.
//!
//! The REST API of the worker writes one row per request, so several rows cannot be changed
//! atomically through it. [`DirectTurso`] talks to the database itself with a token from
//! [`Turso::token`](crate::Turso::token) (or any database token) and runs
//! `BEGIN IMMEDIATE … COMMIT` on one stream:
//!
//! ```ignore
//! let token = turso.token(&uid, &scopes, 600).await?;
//! let db = DirectTurso::new(token.url.as_deref().unwrap(), &token.token)?;
//! db.ensure_table("outcomes", &outcome_row).await?;
//! let id = db
//!     .run_atomic_transaction(None, |tx| Box::pin(async move {
//!         let current = tx.get("outcomes", "v1").await?; // reads before the first write
//!         tx.put("outcomes", "v1", outcome_row).await?;
//!         Ok(current.is_some())
//!     }))
//!     .await?;
//! ```
//!
//! Every error inside the callback, and an error of `COMMIT` itself, rolls the whole
//! transaction back with the server's own `ROLLBACK`. Rows use the same layout as the worker
//! (`id` primary key, `created_at` / `updated_at` in milliseconds, one column per field, objects
//! and arrays as JSON text), so rows written here read back through the REST API and vice versa.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::time::Duration;

use masamune_whisker_model::{ApiError, ApiResult, Row};
use serde_json::{Map, Value, json};

use crate::decode_json_strings;

/// Fault injection points of a transaction, for contract tests.
///
/// Returning an error makes the transaction fail at that point exactly like a network or server
/// error would: the statement is not sent and the transaction is rolled back.
pub trait TransactionHook {
    /// Called before the `index`-th write (0-based) of the transaction is sent.
    fn before_write(&self, _index: usize) -> ApiResult<()> {
        Ok(())
    }

    /// Called before `COMMIT` is sent.
    fn before_commit(&self) -> ApiResult<()> {
        Ok(())
    }
}

/// A database reached directly over HTTPS.
#[derive(Clone)]
pub struct DirectTurso {
    http: reqwest::Client,
    url: String,
    token: String,
    timeout: Duration,
}

impl std::fmt::Debug for DirectTurso {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DirectTurso")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

/// Normalizes `libsql://`, `turso://`, `wss://` and `http(s)://` database URLs to the HTTPS
/// endpoint of the same host. Other schemes are rejected.
pub fn normalize_url(url: &str) -> ApiResult<String> {
    let url = url.trim().trim_end_matches('/');
    let host = ["libsql://", "turso://", "wss://", "https://"]
        .iter()
        .find_map(|scheme| url.strip_prefix(scheme))
        .ok_or_else(|| ApiError::Other(format!("unsupported database url: {url}")))?;
    if host.is_empty() || host.contains('/') {
        return Err(ApiError::Other(format!("unsupported database url: {url}")));
    }
    Ok(format!("https://{host}"))
}

impl DirectTurso {
    /// A connection to the database at `url` authorized by `token`.
    pub fn new(url: &str, token: &str) -> ApiResult<Self> {
        Ok(Self {
            http: reqwest::Client::new(),
            url: normalize_url(url)?,
            token: token.to_owned(),
            timeout: Duration::from_secs(20),
        })
    }

    /// Changes the per-request timeout (20 s by default).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// The HTTPS endpoint.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Runs one statement outside a transaction and returns its rows.
    pub async fn execute(&self, sql: &str, args: &[Value]) -> ApiResult<Vec<Row>> {
        let mut stream = Stream::new(self.clone());
        let rows = stream.execute(sql, args).await;
        stream.close().await;
        rows
    }

    /// Creates `table` with the worker's layout when it is missing and adds a column for every
    /// field of `sample` that the table does not have yet. Schema changes happen outside of
    /// transactions, so call this before [`DirectTurso::run_atomic_transaction`].
    pub async fn ensure_table(&self, table: &str, sample: &Row) -> ApiResult<()> {
        let name = quote(table)?;
        self.execute(
            &format!(
                "CREATE TABLE IF NOT EXISTS {name} (id TEXT PRIMARY KEY, created_at INTEGER, updated_at INTEGER)"
            ),
            &[],
        )
        .await?;
        let existing: Vec<String> = self
            .execute(&format!("PRAGMA table_info({name})"), &[])
            .await?
            .into_iter()
            .filter_map(|row| row.get("name").and_then(Value::as_str).map(str::to_owned))
            .collect();
        for (field, value) in sample {
            if field.starts_with('@') || existing.iter().any(|c| c == field) {
                continue;
            }
            let kind = match value {
                Value::Bool(_) => "INTEGER",
                Value::Number(n) if n.is_i64() || n.is_u64() => "INTEGER",
                Value::Number(_) => "REAL",
                _ => "TEXT",
            };
            let result = self
                .execute(
                    &format!("ALTER TABLE {name} ADD COLUMN {} {kind}", quote(field)?),
                    &[],
                )
                .await;
            match result {
                Ok(_) => {}
                // Another writer added it first.
                Err(ApiError::Other(message)) if message.contains("duplicate column") => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// Opens a transaction (`BEGIN IMMEDIATE`). Prefer
    /// [`DirectTurso::run_atomic_transaction`], which always commits or rolls back.
    pub async fn begin(&self, hook: Option<Rc<dyn TransactionHook>>) -> ApiResult<Transaction> {
        let mut stream = Stream::new(self.clone());
        if let Err(error) = stream.execute("BEGIN IMMEDIATE", &[]).await {
            stream.close().await;
            return Err(error);
        }
        Ok(Transaction {
            stream,
            hook,
            writes: 0,
        })
    }

    /// Runs `body` in one transaction. The transaction commits when `body` succeeds; an error of
    /// `body` or of the commit rolls every change back and is returned.
    pub async fn run_atomic_transaction<T, F>(
        &self,
        hook: Option<Rc<dyn TransactionHook>>,
        body: F,
    ) -> ApiResult<T>
    where
        F: for<'a> FnOnce(&'a mut Transaction) -> Pin<Box<dyn Future<Output = ApiResult<T>> + 'a>>,
    {
        let mut tx = self.begin(hook).await?;
        match body(&mut tx).await {
            Ok(value) => tx.commit().await.map(|()| value),
            Err(error) => {
                tx.rollback().await;
                Err(error)
            }
        }
    }
}

/// An open transaction. Dropping it without [`Transaction::commit`] leaves the rollback to the
/// server's stream timeout, so finish it explicitly.
pub struct Transaction {
    stream: Stream,
    hook: Option<Rc<dyn TransactionHook>>,
    writes: usize,
}

impl Transaction {
    /// Runs a read statement inside the transaction.
    pub async fn query(&mut self, sql: &str, args: &[Value]) -> ApiResult<Vec<Row>> {
        self.stream.execute(sql, args).await
    }

    /// Runs a write statement inside the transaction (counted for [`TransactionHook`]).
    pub async fn write(&mut self, sql: &str, args: &[Value]) -> ApiResult<Vec<Row>> {
        if let Some(hook) = &self.hook {
            hook.before_write(self.writes)?;
        }
        self.writes += 1;
        self.stream.execute(sql, args).await
    }

    /// The row `id` of `table` (JSON text decoded), if any.
    pub async fn get(&mut self, table: &str, id: &str) -> ApiResult<Option<Row>> {
        let sql = format!("SELECT * FROM {} WHERE id = ? LIMIT 1", quote(table)?);
        Ok(self
            .query(&sql, &[json!(id)])
            .await?
            .into_iter()
            .next()
            .map(decode_json_strings))
    }

    /// Rows of `table` whose `field` equals `value` (JSON text decoded), ordered by `id`.
    pub async fn find(&mut self, table: &str, field: &str, value: &Value) -> ApiResult<Vec<Row>> {
        let sql = format!(
            "SELECT * FROM {} WHERE {} = ? ORDER BY id",
            quote(table)?,
            quote(field)?
        );
        Ok(self
            .query(&sql, std::slice::from_ref(value))
            .await?
            .into_iter()
            .map(decode_json_strings)
            .collect())
    }

    /// Writes `row` as `id` of `table` (insert or replace). Keys starting with `@` are dropped,
    /// `created_at` is kept when present (otherwise now) and `updated_at` is now.
    pub async fn put(&mut self, table: &str, id: &str, row: Row) -> ApiResult<()> {
        let row = crate::build_save_row(id, row);
        let keys: Vec<&String> = row.keys().collect();
        let columns = keys
            .iter()
            .map(|key| quote(key))
            .collect::<ApiResult<Vec<_>>>()?
            .join(", ");
        let placeholders = vec!["?"; keys.len()].join(", ");
        let sql = format!(
            "INSERT OR REPLACE INTO {} ({columns}) VALUES ({placeholders})",
            quote(table)?
        );
        let args: Vec<Value> = keys.iter().map(|key| encode_value(&row[*key])).collect();
        self.write(&sql, &args).await.map(drop)
    }

    /// Deletes the row `id` of `table`.
    pub async fn delete(&mut self, table: &str, id: &str) -> ApiResult<()> {
        let sql = format!("DELETE FROM {} WHERE id = ?", quote(table)?);
        self.write(&sql, &[json!(id)]).await.map(drop)
    }

    /// Commits. A failed commit (including a [`TransactionHook::before_commit`] error) is rolled
    /// back before the error is returned.
    pub async fn commit(mut self) -> ApiResult<()> {
        let hooked = match &self.hook {
            Some(hook) => hook.before_commit(),
            None => Ok(()),
        };
        let result = match hooked {
            Ok(()) => self.stream.execute("COMMIT", &[]).await.map(drop),
            Err(error) => Err(error),
        };
        match result {
            Ok(()) => {
                self.stream.close().await;
                Ok(())
            }
            Err(error) => {
                self.rollback().await;
                Err(error)
            }
        }
    }

    /// Rolls every change back with the server's `ROLLBACK` and closes the stream.
    pub async fn rollback(mut self) {
        if let Err(error) = self.stream.execute("ROLLBACK", &[]).await {
            // "no transaction is active" after a failed COMMIT means it is already rolled back.
            log::warn!("turso: rollback: {error}");
        }
        self.stream.close().await;
    }
}

/// One Hrana stream (a server-side connection kept by the baton).
struct Stream {
    db: DirectTurso,
    baton: Option<String>,
    base_url: Option<String>,
    closed: bool,
}

impl Stream {
    fn new(db: DirectTurso) -> Self {
        Self {
            db,
            baton: None,
            base_url: None,
            closed: false,
        }
    }

    async fn pipeline(&mut self, requests: Vec<Value>) -> ApiResult<Vec<Value>> {
        let base = self.base_url.clone().unwrap_or_else(|| self.db.url.clone());
        let body = json!({ "baton": self.baton, "requests": requests });
        let response = self
            .db
            .http
            .post(format!("{base}/v2/pipeline"))
            .bearer_auth(&self.db.token)
            .json(&body)
            .timeout(self.db.timeout)
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    ApiError::Timeout
                } else {
                    ApiError::Network(e.to_string())
                }
            })?;
        let status = response.status().as_u16();
        let text = response
            .text()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;
        if !(200..300).contains(&status) {
            return Err(ApiError::Http { status, body: text });
        }
        let value: Value =
            serde_json::from_str(&text).map_err(|e| ApiError::Decode(e.to_string()))?;
        self.baton = value
            .get("baton")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if let Some(url) = value.get("base_url").and_then(Value::as_str) {
            self.base_url = Some(url.trim_end_matches('/').to_owned());
        }
        Ok(value
            .get("results")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    async fn execute(&mut self, sql: &str, args: &[Value]) -> ApiResult<Vec<Row>> {
        if self.closed {
            return Err(ApiError::Other("turso stream is closed".into()));
        }
        let stmt = json!({
            "sql": sql,
            "args": args.iter().map(to_hrana).collect::<Vec<_>>(),
            "want_rows": true,
        });
        let results = self
            .pipeline(vec![json!({ "type": "execute", "stmt": stmt })])
            .await?;
        let result = results
            .into_iter()
            .next()
            .ok_or_else(|| ApiError::Decode("empty pipeline result".into()))?;
        match result.get("type").and_then(Value::as_str) {
            Some("ok") => Ok(rows(&result["response"]["result"])),
            Some("error") => Err(ApiError::Other(
                result["error"]["message"]
                    .as_str()
                    .unwrap_or("statement failed")
                    .to_owned(),
            )),
            _ => Err(ApiError::Decode(format!("unexpected result: {result}"))),
        }
    }

    async fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if self.baton.is_some() {
            let _ = self.pipeline(vec![json!({ "type": "close" })]).await;
        }
    }
}

fn quote(identifier: &str) -> ApiResult<String> {
    let valid = !identifier.is_empty()
        && identifier
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !identifier.starts_with(|c: char| c.is_ascii_digit());
    if !valid {
        return Err(ApiError::Other(format!("invalid identifier: {identifier}")));
    }
    Ok(format!("\"{identifier}\""))
}

/// How the worker stores a JSON value in a column.
fn encode_value(value: &Value) -> Value {
    match value {
        Value::Object(_) | Value::Array(_) => Value::String(value.to_string()),
        Value::Bool(b) => json!(i64::from(*b)),
        other => other.clone(),
    }
}

fn to_hrana(value: &Value) -> Value {
    match value {
        Value::Null => json!({ "type": "null" }),
        Value::Bool(b) => json!({ "type": "integer", "value": i64::from(*b).to_string() }),
        Value::Number(n) if n.is_i64() || n.is_u64() => {
            json!({ "type": "integer", "value": n.to_string() })
        }
        Value::Number(n) => json!({ "type": "float", "value": n.as_f64().unwrap_or_default() }),
        Value::String(s) => json!({ "type": "text", "value": s }),
        other => json!({ "type": "text", "value": other.to_string() }),
    }
}

fn from_hrana(value: &Value) -> Value {
    match value.get("type").and_then(Value::as_str) {
        Some("integer") => value["value"]
            .as_str()
            .and_then(|s| s.parse::<i64>().ok())
            .map(Value::from)
            .unwrap_or(Value::Null),
        Some("float") => value["value"].clone(),
        Some("text") | Some("blob") => value["value"].clone(),
        _ => Value::Null,
    }
}

fn rows(result: &Value) -> Vec<Row> {
    let columns: Vec<String> = result["cols"]
        .as_array()
        .map(|cols| {
            cols.iter()
                .map(|c| c["name"].as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .unwrap_or_default();
    result["rows"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|row| {
                    let mut map = Map::new();
                    if let Some(cells) = row.as_array() {
                        for (column, cell) in columns.iter().zip(cells) {
                            map.insert(column.clone(), from_hrana(cell));
                        }
                    }
                    map
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_normalized_to_https() {
        assert_eq!(
            normalize_url("libsql://db-x.turso.io").unwrap(),
            "https://db-x.turso.io"
        );
        assert_eq!(
            normalize_url("turso://db-x.turso.io/").unwrap(),
            "https://db-x.turso.io"
        );
        assert!(normalize_url("http://db-x.turso.io").is_err());
        assert!(normalize_url("https://db-x.turso.io/v2").is_err());
    }

    #[test]
    fn values_round_trip_through_hrana() {
        for value in [json!(null), json!(42), json!(1.5), json!("text")] {
            assert_eq!(from_hrana(&to_hrana(&value)), value);
        }
        assert_eq!(encode_value(&json!(true)), json!(1));
        assert_eq!(encode_value(&json!({"a": 1})), json!("{\"a\":1}"));
    }

    #[test]
    fn identifiers_are_validated() {
        assert_eq!(quote("outcome_keys").unwrap(), "\"outcome_keys\"");
        assert!(quote("a;drop").is_err());
        assert!(quote("1a").is_err());
    }

    #[test]
    fn rows_map_columns() {
        let result = json!({
            "cols": [{"name": "id"}, {"name": "n"}],
            "rows": [[{"type": "text", "value": "a"}, {"type": "integer", "value": "3"}]],
        });
        let rows = rows(&result);
        assert_eq!(rows[0]["id"], json!("a"));
        assert_eq!(rows[0]["n"], json!(3));
    }
}
