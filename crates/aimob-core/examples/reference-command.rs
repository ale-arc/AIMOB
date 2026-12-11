//! Offline adapter for the public compilation and method-command boundaries.

use aimob_core::{CoreError, domain::Document, methods::prepare};
use aimob_engine::{
    canonical::canonical_hash,
    methods::{Command, Method},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    error::Error,
    io::{self, Read},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    id: String,
    method: String,
    document: Value,
}

fn execute(input: Input) -> Result<Value, Box<dyn Error>> {
    let document: Document = serde_json::from_value(input.document)?;
    let document_hash = canonical_hash(&serde_json::to_value(&document)?)?;
    let command = match Method::try_from(input.method.as_str())
        .map_err(|error| CoreError::invalid(error.to_string()))
        .and_then(|method| prepare(&document, method))
    {
        Ok(command) => command,
        Err(error) => {
            return Ok(json!({
                "id": input.id,
                "status": "rejected",
                "error": error.to_string(),
                "documentHash": document_hash
            }));
        }
    };
    let wire = command.clone().into_wire();
    let input_hash = canonical_hash(&wire)?;
    let result = match command.execute() {
        Ok(result) => result,
        Err(error) => {
            return Ok(json!({
                "id": input.id,
                "status": "failed",
                "error": error.to_string(),
                "command": wire,
                "inputHash": input_hash,
                "documentHash": document_hash
            }));
        }
    };
    let result_hash = result.hash()?;
    let replay_hash = Command::decode(Method::try_from(input.method.as_str())?, wire.clone())?
        .execute()?
        .hash()?;
    Ok(json!({
        "id": input.id,
        "status": "completed",
        "command": wire,
        "documentHash": document_hash,
        "inputHash": input_hash,
        "resultHash": result_hash,
        "replayResultHash": replay_hash,
        "result": result.into_wire()
    }))
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut content = String::new();
    io::stdin().read_to_string(&mut content)?;
    let inputs: Vec<Input> = serde_json::from_str(&content)?;
    let results = inputs.into_iter().map(execute).collect::<Result<Vec<_>, _>>()?;
    println!("{}", serde_json::to_string(&results)?);
    Ok(())
}
