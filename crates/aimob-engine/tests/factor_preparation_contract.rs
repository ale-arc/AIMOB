use aimob_engine::{
    factors::source_contract::contract,
    methods::{Command, Method},
};
use serde_json::{Value, json};

fn preparation_request() -> Value {
    json!({
        "sources_contract": contract(),
        "preparation": {
            "subjectId": "12345678-1234-4234-8234-123456789abc",
            "referenceDate": "2026-10-06",
            "contextKeys": {"regionKey":"region","typologyKey":"typology"},
            "reference": {
                "kind": "appraised_property", "id": "12345678-1234-4234-8234-123456789abc",
                "designation": "Avaliando DEMO", "values": {"area": 10},
                "texts": {"region": "DEMO", "typology": "DEMO"},
                "justification": "Referência real explicitamente identificada para a preparação DEMO."
            },
            "priceBasis": {
                "dependentKey": "price", "label": "Preço observado", "unit": "BRL/m2",
                "category": {"kind": "unit", "baseKey": "area", "currencyUnit": "BRL", "baseUnit": "m2"},
                "baseLabel": "Área", "referenceBase": 10,
                "source": "Base declarada no caso; verificação documental ainda pendente."
            },
            "canonicalSampleHash": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "elements": [
                {"id":"A","observedValue":100,"values":{"area":10},"texts":{"region":"DEMO","typology":"DEMO"},"dataNature":"offer","collectedAt":"2026-10-01","source":"Dado DEMO A","excluded":false,"justification":"","baseValue":10,"assignment":{"elementId":"A","offer":{"value":1,"justification":"Oferta sem desconto aplicado, condição DEMO explicitamente declarada."},"factors":[]}},
                {"id":"B","observedValue":110,"values":{"area":10},"texts":{"region":"DEMO","typology":"DEMO"},"dataNature":"transaction","collectedAt":"2026-10-01","source":"Dado DEMO B","excluded":false,"justification":"","baseValue":10,"assignment":{"elementId":"B","offer":{"value":1,"justification":"Transação efetiva sem componente de anúncio, conforme declaração DEMO."},"factors":[]}},
                {"id":"C","observedValue":120,"values":{"area":10},"texts":{"region":"DEMO","typology":"DEMO"},"dataNature":"transaction","collectedAt":"2026-10-01","source":"Dado DEMO C","excluded":false,"justification":"","baseValue":10,"assignment":{"elementId":"C","offer":{"value":1,"justification":"Transação efetiva sem componente de anúncio, conforme declaração DEMO."},"factors":[]}}
            ],
            "sourceVersions": []
        }
    })
}

#[test]
fn a_canonical_preparation_preserves_the_sample_without_calculating_or_adopting() {
    let request = preparation_request();
    let result = Command::decode(Method::Factors, request.clone()).unwrap().execute().unwrap();
    assert!(result.adoption_basis("12345678-1234-4234-8234-123456789abc").is_err());
    let result = result.into_wire();
    assert_eq!(result["classification"], "source_preparation");
    assert_eq!(result["preparation"], request["preparation"]);
    assert_eq!(result["scientificQualification"]["status"], "not_established");
    assert_eq!(result["eligibility"]["adoption"], false);
    assert!(result.get("central_estimate").is_none());
    assert!(result.get("mean_confidence_interval").is_none());
}

#[test]
fn a_source_publication_cannot_be_substituted_under_its_original_hash() {
    let mut request = preparation_request();
    request["preparation"]["sourceVersions"] = json!([source_version()]);
    assert!(Command::decode(Method::Factors, request).is_err());
}

fn source_version() -> Value {
    json!({
        "sourceId":"source-A","version":1,"scope":"organization","appraisalId":null,
        "document":{"title":"Fonte DEMO","origin":"author_study","authorEntity":"Autor DEMO",
            "methodology":"Descrição DEMO","sampling":"Amostragem DEMO","calculations":"Cálculos DEMO",
            "composition":"additive_with_separate_offer",
            "applicationField":{"characteristics":[],"typologies":[],"regions":[],"validFrom":"","validUntil":""},
            "ascertainedAt":"","reviewedAt":"","conditions":"","limitations":"","evidenceRefs":[]},
        "evidenceSnapshots":[],"actorId":"actor-DEMO","recordedAt":"2026-10-06T15:00:00Z","hash":"0".repeat(64),
        "application":{"state":"pending","reasons":["Campo de aplicação ausente."]},
        "scientificQualification":{"status":"not_established","reasons":["DEMO não qualifica ciência."]}
    })
}

fn seal_source(version: &mut Value) {
    let mut publication = version.clone();
    for key in ["hash", "application", "scientificQualification"] {
        publication.as_object_mut().unwrap().remove(key);
    }
    version["hash"] = json!(aimob_engine::canonical::canonical_hash(&publication).unwrap());
}

#[test]
fn missing_dates_remain_pending_but_an_impossible_calendar_date_is_refused() {
    let mut request = preparation_request();
    let mut version = source_version();
    seal_source(&mut version);
    request["preparation"]["sourceVersions"] = json!([version.clone()]);
    assert!(Command::decode(Method::Factors, request.clone()).is_ok());
    version["document"]["reviewedAt"] = json!("2026-02-30");
    seal_source(&mut version);
    request["preparation"]["sourceVersions"] = json!([version]);
    assert!(Command::decode(Method::Factors, request).is_err());
}

#[test]
fn a_derived_documentary_assessment_cannot_promote_an_incomplete_source() {
    let mut request = preparation_request();
    let mut version = source_version();
    version["application"]["state"] = json!("documented");
    seal_source(&mut version);
    request["preparation"]["sourceVersions"] = json!([version]);
    assert!(Command::decode(Method::Factors, request).is_err());
}

#[test]
fn an_inverted_source_field_is_refused_before_it_can_be_used() {
    let mut request = preparation_request();
    let mut version = source_version();
    version["document"]["applicationField"]["characteristics"] = json!([
        {"key":"area","minimum":2.0,"maximum":0.5,"inputField":null}
    ]);
    seal_source(&mut version);
    request["preparation"]["sourceVersions"] = json!([version]);
    assert!(Command::decode(Method::Factors, request).is_err());
}
