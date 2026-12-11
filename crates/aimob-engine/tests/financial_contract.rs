use aimob_engine::financial::execute;
use serde_json::json;

#[test]
fn cost_and_evolutive_keep_exact_decimal_components() {
    let cost=execute("cost",&json!({"land_value":"300000","reproduction_cost":"420000","depreciation_rate":"0.20","indirect_costs":"24000"})).unwrap();
    assert_eq!(cost["total_value"], "660000.00");
    assert_eq!(cost["components"]["depreciated_improvements"], "336000.00");
    let evolutive=execute("evolutive",&json!({"land_value":"300000","improvements_value":"336000","commercialization_factor":"1.05"})).unwrap();
    assert_eq!(evolutive["total_value"], "667800.00");
}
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
fn servitude_preserves_assumptions() {
    let servitude=execute("servitude_compensation",&json!({"affected_area":"1200","unit_land_value":"85","restriction_factor":"0.40","additional_damages":"10000"})).unwrap();
    assert_eq!(servitude["total_value"], "50800.00");
}
#[test]
fn money_never_passes_through_double_precision() {
    let cost=execute("cost",&json!({"land_value":"9007199254740993.25","reproduction_cost":"0","depreciation_rate":"0"})).unwrap();
    assert_eq!(cost["total_value"], "9007199254740993.25");
    assert!(execute("cost",&json!({"land_value":9007199254740993_f64,"reproduction_cost":"0","depreciation_rate":"0"})).is_err());
}
