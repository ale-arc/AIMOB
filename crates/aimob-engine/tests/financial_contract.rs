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
fn income_and_cash_flow_match_worked_reference_values() {
    let income=execute("direct_income_capitalization",&json!({"monthly_gross_income":"6000","vacancy_rate":"0.05","monthly_expenses":"900","annual_cap_rate":"0.08"})).unwrap();
    assert_eq!(income["total_value"], "720000.00");
    assert_eq!(income["components"]["net_annual_income"], "57600.00");
    let dcf=execute("discounted_cash_flow",&json!({"annual_cash_flows":["50000","53000","56000"],"annual_discount_rate":"0.10","terminal_value":"700000"})).unwrap();
    assert_eq!(dcf["total_value"], "657250.19");
}
#[test]
fn involutive_and_servitude_preserve_assumptions() {
    let involutive=execute("involutive",&json!({"gross_development_value":"4000000","development_costs":"2400000","marketing_costs":"200000","developer_profit_rate":"0.15","discount_rate":"0.12","development_years":2})).unwrap();
    assert_eq!(involutive["total_value"], "637755.10");
    let servitude=execute("servitude_compensation",&json!({"affected_area":"1200","unit_land_value":"85","restriction_factor":"0.40","additional_damages":"10000"})).unwrap();
    assert_eq!(servitude["total_value"], "50800.00");
}
#[test]
fn money_never_passes_through_double_precision() {
    let cost=execute("cost",&json!({"land_value":"9007199254740993.25","reproduction_cost":"0","depreciation_rate":"0"})).unwrap();
    assert_eq!(cost["total_value"], "9007199254740993.25");
    assert!(execute("cost",&json!({"land_value":9007199254740993_f64,"reproduction_cost":"0","depreciation_rate":"0"})).is_err());
}
