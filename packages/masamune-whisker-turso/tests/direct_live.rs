//! Live check of [`DirectTurso`] against a real database. Runs only when
//! `TURSO_DIRECT_TEST_URL` and `TURSO_DIRECT_TEST_TOKEN` are set (a disposable database).

use std::rc::Rc;

use masamune_whisker_model::{ApiError, ApiResult, Row};
use masamune_whisker_turso::{DirectTurso, TransactionHook};
use serde_json::json;

fn connection() -> Option<DirectTurso> {
    let url = std::env::var("TURSO_DIRECT_TEST_URL").ok()?;
    let token = std::env::var("TURSO_DIRECT_TEST_TOKEN").ok()?;
    Some(DirectTurso::new(&url, &token).unwrap())
}

struct FailSecondWrite;

impl TransactionHook for FailSecondWrite {
    fn before_write(&self, index: usize) -> ApiResult<()> {
        if index == 1 {
            Err(ApiError::Other("injected".into()))
        } else {
            Ok(())
        }
    }
}

fn row(n: i64) -> Row {
    json!({ "n": n, "tags": ["a"], "flag": true })
        .as_object()
        .unwrap()
        .clone()
}

#[tokio::test(flavor = "current_thread")]
async fn commit_and_rollback_on_a_real_database() {
    let Some(db) = connection() else {
        eprintln!("skipped: TURSO_DIRECT_TEST_URL / TURSO_DIRECT_TEST_TOKEN not set");
        return;
    };
    let table = "direct_live_check";
    db.ensure_table(table, &row(0)).await.unwrap();
    db.execute(&format!("DELETE FROM {table}"), &[])
        .await
        .unwrap();

    db.run_atomic_transaction(None, |tx| {
        Box::pin(async move {
            assert!(tx.get(table, "a").await?.is_none());
            tx.put(table, "a", row(1)).await?;
            tx.put(table, "b", row(2)).await
        })
    })
    .await
    .unwrap();

    let hook: Rc<dyn TransactionHook> = Rc::new(FailSecondWrite);
    let result = db
        .run_atomic_transaction(Some(hook), |tx| {
            Box::pin(async move {
                tx.put(table, "a", row(10)).await?;
                tx.delete(table, "b").await
            })
        })
        .await;
    assert!(result.is_err());

    let rows = db
        .execute(&format!("SELECT id, n, tags FROM {table} ORDER BY id"), &[])
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["n"], json!(1));
    assert_eq!(rows[0]["tags"], json!("[\"a\"]"));
    db.execute(&format!("DROP TABLE {table}"), &[])
        .await
        .unwrap();
}
