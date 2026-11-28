//! Data access, with the adapter chosen by flavor (explicit DI).
//!
//! The test flavor uses in-memory runtime adapters seeded by `fixtures`; dev and prod use the
//! real backend. Add one constructor per store (functions, storage, model) here.

use std::cell::Cell;

use masamune_whisker_functions::{
    FunctionRequest, Functions, RestApiFunctionsAdapter, RuntimeFunctionsAdapter,
};
use serde_json::json;

thread_local! {
    /// Counter held by the runtime backend (test flavor). Seeded by `fixtures::apply`.
    static RUNTIME_COUNT: Cell<u32> = const { Cell::new(0) };
}

/// Replaces the counter held by the runtime backend.
pub fn set_runtime_count(count: u32) {
    RUNTIME_COUNT.with(|value| value.set(count));
}

/// In-memory backend used by the test flavor.
pub fn runtime_adapter() -> RuntimeFunctionsAdapter {
    RuntimeFunctionsAdapter::new(|request: FunctionRequest| async move {
        match request.action.as_str() {
            "load_count" => Ok(json!({ "count": RUNTIME_COUNT.with(Cell::get) })),
            _ => Ok(serde_json::Value::Null),
        }
    })
}

/// Backend of this build: the runtime adapter in the test flavor, the REST API otherwise.
pub fn functions() -> Functions {
    if crate::config::uses_runtime_adapters() {
        Functions::new(runtime_adapter())
    } else {
        Functions::new(RestApiFunctionsAdapter::new(crate::config::API_ENDPOINT))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::counter::{CountResponse, LoadCount};

    #[tokio::test]
    async fn runtime_adapter_returns_the_seeded_count() {
        crate::fixtures::seed();
        let functions = Functions::new(runtime_adapter());
        let response = functions.execute(LoadCount).await.unwrap();
        assert_eq!(
            response,
            CountResponse {
                count: crate::fixtures::INITIAL_COUNT
            }
        );
    }
}
