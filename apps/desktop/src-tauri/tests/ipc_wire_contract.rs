//! The committed wire fixtures (`protocols/ipc/0.1.0/wire-fixtures.json`) against the command
//! handler the application registers (`aimob_desktop::invoke_handler`):
//!
//! - every command in its `generate_handler!` list has argument and response fixtures, or is an
//!   exception with a reason;
//! - every argument fixture goes through Tauri's own argument decoding on the mock runtime, and
//!   every key in it is one the command reads, so a renamed parameter fails here and not in the
//!   webview.

use crate::wire;

use aimob_desktop::state::DesktopState;
use serde_json::{Map, Value, json};
use std::{collections::BTreeSet, fs, path::Path};
use tauri::{
    WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};
use tempfile::tempdir;

/// Arguments typed as raw JSON in Rust: they accept anything, so the probe cannot tell whether
/// the command reads them. Each one names the command parameter it is.
const RAW_JSON_ARGS: &[(&str, &str)] = &[("confirm_factor_sample_judgments", "command")];

fn manifest_path(relative: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn fixtures() -> Value {
    let text = fs::read_to_string(manifest_path("../../../protocols/ipc/0.1.0/wire-fixtures.json"))
        .expect("wire fixtures");
    serde_json::from_str(&text).expect("wire fixtures json")
}

/// Command names in the `generate_handler!` list of `src/lib.rs`, the list the app registers.
fn registered_commands() -> BTreeSet<String> {
    let source = fs::read_to_string(manifest_path("src/lib.rs")).expect("lib.rs");
    let list = source
        .split_once("generate_handler![")
        .and_then(|(_, rest)| rest.split_once(']'))
        .expect("generate_handler! list")
        .0;
    let names: BTreeSet<String> = list
        .split(',')
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(|path| path.rsplit("::").next().expect("command name").to_owned())
        .collect();
    assert!(names.len() > 40, "lista de comandos ilegível em src/lib.rs: {names:?}");
    names
}

fn object<'a>(fixtures: &'a Value, key: &str) -> &'a Map<String, Value> {
    fixtures[key].as_object().unwrap_or_else(|| panic!("{key} ausente das fixtures"))
}

#[test]
fn every_registered_command_has_argument_and_response_fixtures() {
    let fixtures = fixtures();
    let commands = object(&fixtures, "commands");
    let exceptions = object(&fixtures, "exceptions");
    let responses = object(&fixtures, "responses");
    let registered = registered_commands();

    let missing: Vec<&String> = registered
        .iter()
        .filter(|name| !commands.contains_key(*name) && !exceptions.contains_key(*name))
        .collect();
    assert!(
        missing.is_empty(),
        "comandos registrados sem fixture de entrada e saída: {missing:?}. Registre-os na \
         jornada (tests/desktop_ipc_integration.rs) com wire.command, ou como exceção com motivo \
         em tests/wire/mod.rs, e regenere com AIMOB_UPDATE_WIRE_FIXTURES=1."
    );
    let unknown: Vec<&String> = commands
        .keys()
        .chain(exceptions.keys())
        .filter(|name| !registered.contains(*name))
        .collect();
    assert!(unknown.is_empty(), "fixtures de comandos que o app não registra: {unknown:?}");
    for (name, reason) in exceptions {
        assert!(!commands.contains_key(name), "{name} é exceção e tem fixture");
        assert!(
            reason.as_str().is_some_and(|reason| reason.trim().len() >= 10),
            "exceção sem motivo: {name}"
        );
    }
    for (name, fixture) in commands {
        let key = fixture["response"].as_str().expect("chave de resposta");
        assert!(responses.contains_key(key), "{name} responde com {key}, sem resposta gravada");
        assert!(fixture["args"].is_object(), "{name}: argumentos precisam ser um objeto");
    }
}

fn mock_webview(state: DesktopState) -> WebviewWindow<MockRuntime> {
    let app = mock_builder()
        .manage(state)
        .manage(aimob_desktop::updates::PendingUpdate::default())
        .invoke_handler(aimob_desktop::invoke_handler())
        .build(mock_context(noop_assets()))
        .expect("mock app");
    WebviewWindowBuilder::new(&app, "main", Default::default()).build().expect("mock webview")
}

fn invoke(webview: &WebviewWindow<MockRuntime>, cmd: &str, args: Value) -> Result<Value, Value> {
    let request = InvokeRequest {
        cmd: cmd.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: "http://tauri.localhost".parse().expect("url"),
        body: InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    // The mock app has no dialog or opener plugin: a command that reaches them panics. With the
    // fixtures' paths it never does, unless the command read a path argument as absent.
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        tauri::test::get_ipc_response(webview, request)
    }))
    .unwrap_or_else(|_| {
        panic!(
            "{cmd} chegou ao diálogo ou ao abridor nativo: o comando leu como ausente um \
             argumento que a fixture envia (parâmetro renomeado no Rust ou no cliente?)"
        )
    })
    .map(|body| body.deserialize::<Value>().expect("json response"))
}

/// Tauri answers an argument it cannot decode with a plain string naming it; the command's own
/// errors are `{ code, message }` objects.
fn rejected_argument(outcome: &Result<Value, Value>) -> Option<&str> {
    let message = outcome.as_ref().err()?.as_str()?;
    message.strip_prefix("invalid args `")?.split('`').next()
}

/// Puts the replay's temporary directory where the normalized fixture says `<tmp>`.
fn localize(value: &Value, root: &str) -> Value {
    match value {
        Value::String(text) => match text.strip_prefix(wire::TEMP_ROOT) {
            Some(rest) => Value::String(format!("{root}{rest}")),
            None => value.clone(),
        },
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| localize(item, root)).collect())
        }
        Value::Object(fields) => Value::Object(
            fields.iter().map(|(key, item)| (key.clone(), localize(item, root))).collect(),
        ),
        other => other.clone(),
    }
}

#[test]
fn argument_fixtures_decode_through_the_registered_handler_and_every_key_is_read() {
    let fixtures = fixtures();
    let dir = tempdir().expect("tempdir");
    let root = dir.path().to_string_lossy().replace('\\', "/");
    let webview = mock_webview(DesktopState::open_in_dir(dir.path().join("data")).expect("state"));

    for (name, fixture) in object(&fixtures, "commands") {
        let args = localize(&fixture["args"], &root);
        let outcome = invoke(&webview, name, args.clone());
        assert_eq!(
            rejected_argument(&outcome),
            None,
            "{name} recusou os argumentos da fixture: {outcome:?}"
        );
        for key in args.as_object().expect("argumentos").keys() {
            if RAW_JSON_ARGS.contains(&(name.as_str(), key.as_str())) {
                continue;
            }
            let mut probe = args.clone();
            probe[key] = json!({ "__wireProbe__": [0] });
            let outcome = invoke(&webview, name, probe);
            assert_eq!(
                rejected_argument(&outcome),
                Some(key.as_str()),
                "{name} não lê o argumento `{key}` da fixture (renomeado no Rust?): {outcome:?}"
            );
        }
    }
}
