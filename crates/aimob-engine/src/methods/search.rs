use crate::{
    EngineError,
    linear::{
        ModelSearchRequest, ModelSearchResult,
        model_search::{SearchObserver, SearchStop, search_linear_models_observed},
    },
};
use serde_json::Value;
pub(super) fn prepare(wire: &Value) -> Result<ModelSearchRequest, EngineError> {
    let request: ModelSearchRequest = serde_json::from_value(wire.clone())?;
    crate::linear::model_search::validate(&request).map_err(EngineError::Domain)?;
    Ok(request)
}
pub(super) fn execute(
    request: &ModelSearchRequest,
    observer: SearchObserver<'_>,
) -> Result<Value, EngineError> {
    let result = search_linear_models_observed(request, observer).map_err(|stop| match stop {
        SearchStop::Refused(reason) => EngineError::Domain(reason),
        SearchStop::Cancelled => EngineError::Cancelled,
    })?;
    serde_json::to_value(result).map_err(Into::into)
}
pub(super) fn recognize(wire: &Value) -> Result<ModelSearchResult, EngineError> {
    let result: ModelSearchResult = serde_json::from_value(wire.clone())?;
    crate::linear::search_table::validate(result.table_contract.as_ref())
        .map_err(EngineError::Domain)?;
    Ok(result)
}
