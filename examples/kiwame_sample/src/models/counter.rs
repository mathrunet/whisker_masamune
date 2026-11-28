//! The saved counter.

use masamune_whisker_functions::{FunctionRequest, FunctionsAction, FunctionsResult};
use serde::Deserialize;

/// Loads the saved counter value.
pub struct LoadCount;

/// Response of [`LoadCount`].
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct CountResponse {
    pub count: u32,
}

impl FunctionsAction for LoadCount {
    type Response = CountResponse;

    fn request(&self) -> FunctionsResult<FunctionRequest> {
        Ok(FunctionRequest::new("load_count"))
    }
}
