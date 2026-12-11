//! Per-column mapping, declared units, content duplicates, provenance and memorized mappings (#718).
use aimob_core::{
    AppraisalService, LocalFsBlobStore, SqliteStore,
    domain::Document,
    import_mappings,
    sample_import::{
        self, ColumnMapping, Decision, DuplicateChoice, ImportInput, ImportSource, Mapping,
        MetadataField, Mode, PER_COLUMN, StateEncoding, Target,
    },
};
use serde_json::json;
use tempfile::tempdir;
use uuid::Uuid;

fn document() -> Document {
    serde_json::from_value(json!({
        "title": "Terrenos urbanos",
        "purpose": "Determinação de valor de mercado",
        "objective": "Avaliação de imóvel urbano",
        "baseDate": "2026-12-10",
        "dependent": {"key": "unit_price", "label": "Valor unitário", "unit": "R$/m²", "representation": "quantitative"},
        "variables": [
            {"key": "area", "label": "Área", "unit": "m²", "representation": "quantitative"},
            {"key": "bairro", "label": "Bairro", "unit": "", "representation": "text"}
        ],
        "subjects": [{"id": Uuid::new_v4(), "designation": "Lote 3", "values": {"area": 400.0}}],
        "sample": [
            {"id": "E-1", "values": {"area": 360.0, "unit_price": 900.0}, "textValues": {"bairro": "Centro"},
             "excluded": false, "justification": "", "source": "Pesquisa"}
        ],
        "independentVariables": ["area"],
        "transformations": {"area": "identity"},
        "dependentTransformation": "identity",
        "confidenceLevel": 0.8,
        "factors": null
    }))
    .expect("documento")
}

fn service() -> (tempfile::TempDir, AppraisalService<SqliteStore, LocalFsBlobStore>) {
    let dir = tempdir().expect("tempdir");
    let store = SqliteStore::open(dir.path().join("aimob.db")).expect("sqlite");
    let blobs = LocalFsBlobStore::new(dir.path().join("blobs")).expect("blobs");
    (dir, AppraisalService::new(store, blobs))
}

fn column(name: &str, target: Target) -> ColumnMapping {
    ColumnMapping { column: name.into(), target, unit: None }
}

fn variable(key: &str) -> Target {
    Target::Variable { key: key.into() }
}

/// Spreadsheet-like table: free headers, text before numbers, an ignored column.
fn columns() -> Vec<ColumnMapping> {
    vec![
        column("Dado", Target::Id),
        column("Endereço", Target::Metadata { field: MetadataField::Address }),
        column("Bairro", variable("bairro")),
        column("Área Total", variable("area")),
        column("Valor Unitário", variable("unit_price")),
        column("Obs", Target::Ignore),
    ]
}

fn input(csv: &str, columns: Vec<ColumnMapping>, mode: Mode) -> ImportInput {
    ImportInput {
        csv: csv.into(),
        mapping: Mapping {
            version: PER_COLUMN,
            id_column: String::new(),
            state_column: None,
            justification_column: None,
            state_encoding: StateEncoding::Asterisk,
            columns,
        },
        mode,
        source: Some(ImportSource {
            file_name: "amostra.xls".into(),
            file_sha256: "a".repeat(64),
            sheet: Some("Dados".into()),
        }),
    }
}

const HEADER: &str = "Dado;Endereço;Bairro;Área Total;Valor Unitário;Obs\n";
const REASON: &str = "Importação da planilha de pesquisa conferida.";

#[test]
fn maps_free_headers_records_provenance_and_memorizes_the_mapping() {
    let (_dir, service) = service();
    let created = service.create_appraisal(document()).expect("criar");
    let csv = format!("{HEADER}E-2;Rua A, 10;Savassi;400;1.050,5;x\nE-3;Rua B, 2;;420;1000;\n");
    let input = input(&csv, columns(), Mode::Merge);

    let preview =
        service.preview_sample_import(created.id, 1, &input, &[], REASON).expect("prévia");
    assert!(preview.can_confirm, "{:?}", preview.blocking_issues);
    let e2 = &preview.rows[0].incoming;
    assert_eq!(e2.values["area"], 400.0);
    assert_eq!(e2.values["unit_price"], 1050.5);
    assert_eq!(e2.text_values["bairro"], "Savassi");
    assert_eq!(e2.address.as_deref(), Some("Rua A, 10"));
    assert!(preview.rows[1].incoming.text_values.is_empty());

    let saved = service
        .confirm_sample_import(created.id, 1, &input, &preview.hash, &[], REASON)
        .expect("confirmar");
    assert_eq!(saved.document.sample.len(), 3);
    let record = saved.document.sample_imports.last().expect("proveniência");
    assert_eq!(record.proposal_hash, preview.hash);
    assert_eq!(record.source.as_ref().and_then(|source| source.sheet.as_deref()), Some("Dados"));
    let area =
        record.mapping.columns.iter().find(|entry| entry.column == "Área Total").expect("área");
    assert_eq!(area.unit.as_deref(), Some("m²"), "a unidade efetiva fica registrada");

    let headers: Vec<String> =
        ["dado", "ENDEREÇO", "Bairro", "Área  Total", "Valor Unitário", "Obs"]
            .map(String::from)
            .into();
    let profile = service.find_import_mapping(&headers).expect("busca").expect("perfil memorizado");
    assert_eq!(profile.columns.len(), 6);
    assert_eq!(profile.signature, import_mappings::signature(&headers));
    service.delete_import_mapping(&profile.signature).expect("apagar");
    assert!(service.find_import_mapping(&headers).expect("busca").is_none());
}

#[test]
fn refuses_incomplete_or_ambiguous_mappings_naming_the_column() {
    let document = document();
    let csv = format!("{HEADER}E-2;Rua A;Savassi;400;1000;\n");
    let refuse = |columns: Vec<ColumnMapping>| {
        sample_import::prepare(&document, &input(&csv, columns, Mode::Merge))
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default()
    };
    let mut duplicated = columns();
    duplicated[5] = column("Obs", variable("area"));
    let error = refuse(duplicated);
    assert!(
        error.contains("Destino duplicado")
            && error.contains("Área Total")
            && error.contains("Obs"),
        "{error}"
    );

    let error = refuse(columns()[..5].to_vec());
    assert!(error.contains("Coluna sem destino no mapeamento: Obs"), "{error}");

    let mut no_price = columns();
    no_price[4] = column("Valor Unitário", Target::Ignore);
    assert!(refuse(no_price).contains("Variável obrigatória sem coluna: unit_price"));

    let mut unknown = columns();
    unknown[5] = column("Obs", variable("padrao"));
    assert!(refuse(unknown).contains("Coluna Obs: a variável padrao não existe no caso"));

    let mut ghost = columns();
    ghost.push(column("Fantasma", Target::Ignore));
    assert!(refuse(ghost).contains("Coluna do mapeamento ausente na planilha: Fantasma"));

    let mut ambiguous = input(&csv, columns(), Mode::Merge);
    ambiguous.mapping.id_column = "Dado".into();
    let error = sample_import::prepare(&document, &ambiguous).err().expect("ambíguo").to_string();
    assert!(error.contains("Mapeamento ambíguo"), "{error}");
}

#[test]
fn divergent_units_block_until_the_mapping_is_corrected() {
    let document = document();
    let csv =
        "Dado;Endereço;Bairro;Área Total (ha);Valor Unitário;Obs\nE-2;Rua A;Savassi;0,04;1000;\n";
    let mut mapped = columns();
    mapped[3] = column("Área Total (ha)", variable("area"));

    let preview = sample_import::prepare(&document, &input(csv, mapped.clone(), Mode::Merge))
        .expect("prévia");
    assert!(
        preview.blocking_issues.iter().any(
            |issue| issue.contains("Unidade do cabeçalho divergente na coluna Área Total (ha)")
        ),
        "{:?}",
        preview.blocking_issues
    );

    mapped[3].unit = Some("ha".into());
    let preview = sample_import::prepare(&document, &input(csv, mapped.clone(), Mode::Merge))
        .expect("prévia");
    assert!(
        preview
            .blocking_issues
            .iter()
            .any(|issue| issue
                .contains("Unidade divergente na coluna Área Total (ha): declarada ha"))
    );
    assert!(!preview.blocking_issues.iter().any(|issue| issue.contains("cabeçalho")));

    let note = "Dado;Endereço;Bairro;Área (total do lote);Valor Unitário;Obs\nE-2;Rua A;Savassi;400;1000;\n";
    let mut noted = columns();
    noted[3] = column("Área (total do lote)", variable("area"));
    let preview =
        sample_import::prepare(&document, &input(note, noted, Mode::Merge)).expect("prévia");
    assert!(
        !preview.blocking_issues.iter().any(|issue| issue.contains("Unidade")),
        "nota entre parênteses não é unidade: {:?}",
        preview.blocking_issues
    );

    let mut text_unit = columns();
    text_unit[2].unit = Some("m".into());
    let error = sample_import::prepare(
        &document,
        &input(&format!("{HEADER}E-2;Rua A;Savassi;400;1000;\n"), text_unit, Mode::Merge),
    )
    .err()
    .expect("unidade em texto")
    .to_string();
    assert!(error.contains("unidade só se declara para variável numérica"), "{error}");
}

#[test]
fn same_values_under_other_ids_need_a_keep_or_discard_decision() {
    let document = document();
    let csv = format!(
        "{HEADER}E-2;Rua A;Savassi;400;1000;\nE-3;Rua A;Savassi;400;1000;\nE-4;Rua C;Centro;360;900;\nE-1;Rua D;Centro;360;900;\n"
    );
    let input = input(&csv, columns(), Mode::Merge);
    let preview = sample_import::review(&document, &input, &[], REASON).expect("prévia");
    let duplicates: Vec<_> = preview.rows.iter().map(|row| row.duplicate_of.as_deref()).collect();
    // E-1 is updated by the file itself, so E-4 repeats it only through the imported row.
    assert_eq!(duplicates, [None, Some("E-2"), None, Some("E-4")]);
    assert!(!preview.can_confirm);

    let decide = |id: &str, choice| Decision {
        id: id.into(),
        choice: None,
        duplicate: Some(choice),
        justification: "Mesmo imóvel anunciado por duas imobiliárias.".into(),
    };
    let decisions = [decide("E-3", DuplicateChoice::Discard), decide("E-1", DuplicateChoice::Keep)];
    let reviewed = sample_import::review(&document, &input, &decisions, REASON).expect("revisão");
    assert!(reviewed.can_confirm, "{:?}", reviewed.blocking_issues);
    assert!(!reviewed.new_ids.contains(&"E-3".to_string()), "descartado não conta como novo");
    let imported = sample_import::confirm(&document, &input, &reviewed.hash, &decisions, REASON)
        .expect("confirmar");
    let ids: Vec<_> = imported.sample.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, ["E-2", "E-4", "E-1"]);

    let against_sample = format!("{HEADER}E-9;Rua Z;Centro;360;900;\n");
    let preview =
        sample_import::prepare(&document, &self::input(&against_sample, columns(), Mode::Merge))
            .expect("prévia");
    assert_eq!(preview.rows[0].duplicate_of.as_deref(), Some("E-1"));
    let replaced =
        sample_import::prepare(&document, &self::input(&against_sample, columns(), Mode::Replace))
            .expect("prévia");
    assert_eq!(replaced.rows[0].duplicate_of, None, "a amostra substituída não conta");

    let wrong = [decide("E-2", DuplicateChoice::Keep)];
    assert!(sample_import::review(&document, &input, &wrong, REASON).is_err());
}

#[test]
fn asterisk_marking_becomes_exclusion_with_a_pending_reason() {
    let document = document();
    let mut mapped = columns();
    mapped[5] = column("Obs", Target::State);
    let csv = format!("{HEADER}E-2;Rua A;Savassi;400;1000;*\nE-3;Rua B;Lourdes;420;1100;\n");
    let preview = sample_import::review(&document, &input(&csv, mapped, Mode::Merge), &[], REASON)
        .expect("prévia");
    assert_eq!(preview.missing_original_reason_ids, ["E-2"]);
    assert!(preview.rows[0].incoming.excluded);
    assert!(!preview.rows[1].incoming.excluded);
    assert!(!preview.can_confirm);
}

#[test]
fn legacy_wire_input_keeps_its_serialization_and_hash() {
    let wire = json!({
        "csv": "id;area;unit_price\nE-2;400;1000\n",
        "mapping": {"idColumn": "id", "stateColumn": null, "justificationColumn": null, "stateEncoding": "canonical"},
        "mode": "merge"
    });
    let legacy: ImportInput = serde_json::from_value(wire.clone()).expect("entrada antiga");
    assert_eq!(serde_json::to_value(&legacy).expect("serializar"), wire);
    let decision: Decision =
        serde_json::from_value(json!({"id": "E-2", "choice": "local", "justification": "x"}))
            .expect("decisão antiga");
    assert_eq!(
        serde_json::to_value(&decision).expect("serializar"),
        json!({"id": "E-2", "choice": "local", "justification": "x"})
    );
    assert!(
        sample_import::prepare(&document(), &legacy).expect("prévia").rows[0]
            .duplicate_of
            .is_none()
    );
}

/// Mapping used by the pasted CSV: headers match variable keys or labels.
fn legacy_input(csv: &str) -> ImportInput {
    ImportInput {
        csv: csv.into(),
        mapping: Mapping {
            version: 1,
            id_column: "id".into(),
            state_column: None,
            justification_column: None,
            state_encoding: StateEncoding::Canonical,
            columns: Vec::new(),
        },
        mode: Mode::Merge,
        source: None,
    }
}

#[test]
fn legacy_csv_reads_declared_provenance_and_pt_br_numbers() {
    let csv = "id;area;unit_price;source;collectedAt;dataNature\n\
               E-2;72,5;6.500,10;Corretor informado;2026-10-01;offer\n\
               E-3;72;6.500;;;\n";
    let preview = sample_import::prepare(&document(), &legacy_input(csv)).expect("prévia");
    let declared = &preview.rows[0].incoming;
    assert_eq!(declared.source, "Corretor informado");
    assert_eq!(declared.collected_at.as_deref(), Some("2026-10-01"));
    assert_eq!(declared.data_nature.as_deref(), Some("offer"));
    assert_eq!(declared.values["area"], 72.5);
    assert_eq!(declared.values["unit_price"], 6500.1);
    let omitted = &preview.rows[1].incoming;
    assert_eq!(omitted.source, "", "origem não declarada não é inventada");
    assert_eq!(omitted.collected_at, None);
    assert_eq!(omitted.data_nature, None);
    assert_eq!(omitted.values["unit_price"], 6500.0);
}

#[test]
fn legacy_csv_refuses_incoherent_facts() {
    let document = document();
    for (csv, expected) in [
        (
            "id;area;unit_price;collectedAt\nE-2;50;1000;2026-02-30\n",
            "Data de coleta inválida na linha 2",
        ),
        (
            "id;area;unit_price;dataNature\nE-2;50;1000;comprovado\n",
            "Natureza do dado inválida na linha 2",
        ),
        ("id;area;unit_price\nE-2;72;6.50\n", "vírgula para decimais"),
        ("id;unit_price\nE-2;1000\n", "Coluna obrigatória ausente: area"),
        (
            "id;area;unit_price\nE-2;50;1000\nE-2;60;1200\n",
            "Identificador vazio ou repetido na linha 3: E-2",
        ),
    ] {
        let error = sample_import::prepare(&document, &legacy_input(csv))
            .err()
            .expect(expected)
            .to_string();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn legacy_csv_neither_requires_nor_reads_derived_columns() {
    let mut document = document();
    document.variables.push(
        serde_json::from_value(json!({
            "key": "bairro_savassi", "label": "Bairro = Savassi", "unit": "",
            "representation": "dichotomous",
            "derivation": {"kind": "indicator", "source": "bairro", "category": "Savassi"}
        }))
        .expect("variável derivada"),
    );
    document.independent_variables.push("bairro_savassi".into());
    // Headers match labels; the derived column carries text that must not be read.
    for csv in [
        "id;Área;unit_price;Bairro\nE-2;72;1000;Savassi\n",
        "id;area;unit_price;bairro;bairro_savassi\nE-2;72;1000;Savassi;lixo\n",
    ] {
        let preview = sample_import::prepare(&document, &legacy_input(csv)).expect("prévia");
        let incoming = &preview.rows[0].incoming;
        assert_eq!(incoming.text_values["bairro"], "Savassi");
        assert!(!incoming.values.contains_key("bairro_savassi"));
    }
}
