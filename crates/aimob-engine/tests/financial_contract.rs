use aimob_engine::financial::execute;
use serde_json::json;

#[test]
fn income_kernels_left_for_their_own_contracts() {
    // A capitalização direta saiu deste kernel na R2 (`income::capitalization`) e o DCF anual
    // simplificado saiu na R3 (`income::dcf`, mensal sobre o cronograma da R1). O involutivo com
    // lucro percentual do empreendedor saiu na R4 (`income::involutive`, aquisição linear).
    assert!(execute("direct_income_capitalization",&json!({"monthly_gross_income":"6000","vacancy_rate":"0.05","monthly_expenses":"900","annual_cap_rate":"0.08"})).is_err());
    assert!(execute("discounted_cash_flow",&json!({"annual_cash_flows":["50000","53000","56000"],"annual_discount_rate":"0.10","terminal_value":"700000"})).is_err());
    assert!(execute("involutive",&json!({"gross_development_value":"4000000","development_costs":"2400000","marketing_costs":"200000","developer_profit_rate":"0.15","discount_rate":"0.12","development_years":2})).is_err());
}
#[test]
fn cost_kernel_left_for_its_own_contract() {
    // O kernel que somava terreno e reprodução depreciada saiu na C2 (`cost::depreciation`):
    // terreno não integra o custo de reedição, e CB não se reconstrói de uma taxa avulsa.
    assert!(
        execute(
            "cost",
            &json!({"land_value":"300000","reproduction_cost":"420000","depreciation_rate":"0.20"})
        )
        .is_err()
    );
}
#[test]
fn servitude_preserves_assumptions() {
    let servitude=execute("servitude_compensation",&json!({"affected_area":"1200","unit_land_value":"85","restriction_factor":"0.40","additional_damages":"10000"})).unwrap();
    assert_eq!(servitude["total_value"], "50800.00");
}
#[test]
fn evolutive_kernel_left_for_its_own_contract() {
    // O evolutivo saiu deste kernel na C3 (`cost::evolutive`): CB vem da reedição do caso, VT de
    // uma fonte identificada e FC declara sua natureza.
    assert!(
        execute(
            "evolutive",
            &json!({"land_value":"300000","improvements_value":"336000","commercialization_factor":"1.05"})
        )
        .is_err()
    );
}
#[test]
fn money_never_passes_through_double_precision() {
    let input = |area: serde_json::Value| json!({"affected_area":area,"unit_land_value":"1","restriction_factor":"1"});
    let servitude =
        execute("servitude_compensation", &input(json!("9007199254740993.25"))).unwrap();
    assert_eq!(servitude["total_value"], "9007199254740993.25");
    assert!(execute("servitude_compensation", &input(json!(9007199254740993_f64))).is_err());
}
