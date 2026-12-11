//! Contrato da capitalização direta da renda estabilizada (R2). Os valores esperados vêm das
//! frações trabalhadas à mão e da referência independente de `aimob-privado@85cf6cf5`
//! (`income_capitalization_contract.rs`), nunca do próprio motor.
use aimob_engine::financial::income::capitalization::{
    Capitalization, Refusal, Representation, Sign, contract,
};
use serde_json::{Value, json};

fn pending() -> Value {
    json!({"state":"pending","statement":"Referência aritmética sintética; nenhuma fonte real."})
}

fn declared() -> Value {
    json!({"state":"declared","statement":"Contrato de locação vigente.","ascertainedAt":"2026-01-15"})
}

fn wire() -> Value {
    json!({
        "monetaryBasis":{"currency":"BRL","baseDate":"2026-10-07","regime":"real"},
        "income":{
            "rentalBasis":"market","grossMonthlyRent":"1000.00","rentSource":pending(),
            "vacancyRate":"0","vacancySource":pending(),"defaultRate":"0","defaultSource":pending(),
            "expenses":[],"recoveries":[]
        },
        "stabilization":pending(),
        "capitalizationRate":{"value":"0.06","period":"annual","regime":"real","source":pending()}
    })
}

fn parse(value: Value) -> Result<Capitalization, serde_json::Error> {
    serde_json::from_value(value)
}

fn run(value: Value) -> aimob_engine::financial::income::capitalization::Valuation {
    parse(value).expect("typed capitalization").capitalize().expect("capitalized")
}

fn refused(value: Value) -> bool {
    parse(value).map_or(true, |capitalization| capitalization.capitalize().is_err())
}

fn expense(id: &str, kind: &str, amount: &str, payer: &str, included: bool) -> Value {
    json!({"id":id,"kind":kind,"amount":amount,"payer":payer,"includedInNetIncome":included,"source":pending()})
}

#[test]
fn annual_capitalization_uses_twelve_months_of_net_rent_without_qualifying_anything() {
    let valuation = run(wire());
    // Referência independente: 12 × 1000 / 0,06 = 200000.
    assert_eq!(valuation.formation.net_monthly_income.exact, "1000");
    assert_eq!(valuation.temporal_basis.months_capitalized, 12);
    assert_eq!(valuation.temporal_basis.capitalized_income.exact, "12000");
    assert_eq!(valuation.value.amount, "200000");
    assert_eq!(valuation.value.display2, "200000.00");
    assert_eq!(valuation.value.sign, Sign::Positive);
    assert_eq!(valuation.value.representation, Representation::ExactTerminating);
    assert_eq!(valuation.value.absolute_error_bound, "0");
    assert!(!valuation.adoption_eligible);
    assert!(valuation.refusals.contains(&Refusal::ContractNotQualified));
    assert_eq!(valuation.contract, contract());
    let mut raw = wire();
    raw["capitalizationRate"]["value"] = json!("0.0600");
    let raw = run(raw);
    assert_eq!(raw.temporal_basis.rate.value, "0.0600", "a taxa declarada fica como veio");
    assert_eq!(raw.value.ratio.denominator, "0.06");
}

#[test]
fn vacancy_default_and_linked_recoveries_form_the_same_net_income_in_annual_and_monthly_basis() {
    let mut input = wire();
    input["income"]["vacancyRate"] = json!("0.1");
    input["income"]["defaultRate"] = json!("0.1");
    input["income"]["expenses"] = json!([
        expense("maintenance", "owner_expense", "100", "owner", true),
        expense("tax", "operation_tax", "50", "owner", true),
        expense("reserve", "reinvestment", "20", "owner", true),
        expense("tenant", "owner_expense", "30", "tenant", false)
    ]);
    input["income"]["recoveries"] =
        json!([{"id":"reimbursement","expenseId":"maintenance","amount":"40","source":pending()}]);
    let annual = run(input.clone());
    // À mão: vacância 10% de 1000 = 100; inadimplência 10% do saldo 900 = 90 (não de 1000);
    // encargos do proprietário 170, menos a recuperação 40: 810 − 170 + 40 = 680.
    let formation = &annual.formation;
    assert_eq!(formation.vacancy_loss.exact, "100");
    assert_eq!(formation.income_after_vacancy.exact, "900");
    assert_eq!(formation.default_loss.exact, "90");
    assert_eq!(formation.income_after_losses.exact, "810");
    assert_eq!(formation.expense_total.exact, "170");
    assert_eq!(formation.recovery_total.exact, "40");
    assert_eq!(formation.net_monthly_income.exact, "680");
    let tenant = formation.expenses.iter().find(|line| line.id == "tenant").unwrap();
    assert_eq!(tenant.deduction.exact, "0", "encargo do ocupante não abate a renda");
    let maintenance = formation.expenses.iter().find(|line| line.id == "maintenance").unwrap();
    assert_eq!(maintenance.net_expense.exact, "60");
    assert_eq!(annual.value.amount, "136000");
    input["capitalizationRate"]["period"] = json!("monthly");
    input["capitalizationRate"]["value"] = json!("0.005");
    let monthly = run(input);
    assert_eq!(monthly.temporal_basis.months_capitalized, 1);
    assert_eq!(monthly.temporal_basis.capitalized_income.exact, "680");
    assert_eq!(monthly.value.amount, "136000");
}

#[test]
fn rational_evidence_distinguishes_approximation_and_rounds_cents_from_the_original_ratio() {
    let mut input = wire();
    input["capitalizationRate"]["value"] = json!("0.07");
    let valuation = run(input.clone());
    // Fração 1200000/7, independente do motor.
    assert_eq!(valuation.value.amount, "171428.57142857");
    assert_eq!(valuation.value.display2, "171428.57");
    assert_eq!(valuation.value.representation, Representation::RoundedDecimal);
    assert_eq!(valuation.value.absolute_error_bound, "0.000000005");
    assert_eq!(valuation.value.ratio.numerator, "12000");
    assert_eq!(valuation.value.ratio.denominator, "0.07");
    assert_eq!(valuation.value.ratio.policy, "income-rational-8@1.0.0");
    // 1/200,000001 fica abaixo de 0,005, embora a aproximação de oito casas seja 0,005.
    input["income"]["grossMonthlyRent"] = json!("1");
    input["capitalizationRate"]["period"] = json!("monthly");
    input["capitalizationRate"]["value"] = json!("200.000001");
    let below_half = run(input);
    assert_eq!(below_half.value.amount, "0.005");
    assert_eq!(below_half.value.display2, "0.00");
    assert_eq!(below_half.value.sign, Sign::Positive);
}

#[test]
fn zero_and_negative_values_stay_visible_and_block_adoption_independently() {
    let mut input = wire();
    input["income"]["grossMonthlyRent"] = json!("0");
    let zero = run(input.clone());
    assert_eq!(zero.value.amount, "0");
    assert_eq!(zero.value.sign, Sign::Zero);
    assert!(zero.refusals.contains(&Refusal::NonpositiveValue));
    input["income"]["grossMonthlyRent"] = json!("1");
    input["income"]["expenses"] = json!([expense("charge", "owner_expense", "2", "owner", true)]);
    input["capitalizationRate"]["period"] = json!("monthly");
    input["capitalizationRate"]["value"] = json!("200.000001");
    let negative = run(input);
    assert_eq!(negative.formation.net_monthly_income.exact, "-1");
    assert_eq!(negative.value.amount, "-0.005");
    assert_eq!(negative.value.display2, "0.00");
    assert_eq!(negative.value.sign, Sign::Negative);
    assert!(negative.refusals.contains(&Refusal::NonpositiveValue));
    assert!(!negative.adoption_eligible);
}

#[test]
fn exact_tiny_quotients_survive_but_nonzero_rounding_to_zero_and_overflow_are_refused() {
    let mut input = wire();
    input["capitalizationRate"]["period"] = json!("monthly");
    input["income"]["grossMonthlyRent"] = json!("0.0000000000000000000000000001");
    input["capitalizationRate"]["value"] = json!("1");
    let tiny = run(input.clone());
    assert_eq!(tiny.value.amount, "0.0000000000000000000000000001");
    assert_eq!(tiny.value.sign, Sign::Positive);
    input["capitalizationRate"]["value"] = json!("0.0000000000000000000000000003");
    assert_eq!(run(input.clone()).value.amount, "0.33333333");
    input["capitalizationRate"]["value"] = json!("3");
    assert!(refused(input.clone()), "não zero arredondado a zero é recusado");
    input["income"]["grossMonthlyRent"] = json!("79228162514264337593543950335");
    input["capitalizationRate"]["value"] = json!("1");
    let maximum = run(input.clone());
    assert_eq!(maximum.value.amount, "79228162514264337593543950335");
    assert_eq!(maximum.value.display2, "79228162514264337593543950335.00");
    input["capitalizationRate"]["value"] = json!("0.1");
    assert!(refused(input), "estouro é recusado, nunca arredondado");
}

#[test]
fn malformed_premises_and_contradictory_or_duplicated_charges_are_refused() {
    for (pointer, value) in [
        ("/income/rentalBasis", json!("")),
        ("/income/grossMonthlyRent", json!(1000)),
        ("/income/grossMonthlyRent", json!("-1")),
        ("/income/vacancyRate", json!("1.1")),
        ("/income/defaultRate", json!("-0.1")),
        ("/capitalizationRate/value", json!("0")),
        ("/capitalizationRate/regime", json!("nominal")),
        ("/income/rentSource/state", json!("qualified")),
        ("/stabilization/state", json!("declared")),
        ("/monetaryBasis/currency", json!("USD")),
    ] {
        let mut invalid = wire();
        *invalid.pointer_mut(pointer).unwrap() = value;
        assert!(refused(invalid), "deve recusar {pointer}");
    }
    let mut invalid = wire();
    invalid["income"]["expenses"] =
        json!([expense("charge", "owner_expense", "100", "tenant", true)]);
    assert!(refused(invalid.clone()), "encargo do ocupante não entra no líquido do proprietário");
    invalid["income"]["expenses"] =
        json!([expense("charge", "investor_income_tax", "100", "owner", true)]);
    assert!(refused(invalid.clone()), "IR particular do investidor fica fora");
    invalid["income"]["expenses"] = json!([
        expense("charge", "owner_expense", "100", "owner", true),
        expense("charge", "operation_tax", "1", "owner", true)
    ]);
    assert!(refused(invalid.clone()), "despesa repetida");
    invalid["income"]["expenses"] =
        json!([expense("charge", "owner_expense", "100", "owner", true)]);
    invalid["income"]["recoveries"] =
        json!([{"id":"recovery","expenseId":"charge","amount":"101","source":pending()}]);
    assert!(refused(invalid.clone()), "recuperação acima da despesa");
    invalid["income"]["recoveries"][0]["expenseId"] = json!("missing");
    invalid["income"]["recoveries"][0]["amount"] = json!("1");
    assert!(refused(invalid.clone()), "recuperação sem despesa");
    invalid["income"]["recoveries"][0]["expenseId"] = json!("charge");
    let duplicate = invalid["income"]["recoveries"][0].clone();
    invalid["income"]["recoveries"].as_array_mut().unwrap().push(duplicate);
    assert!(refused(invalid.clone()), "recuperação repetida");
    invalid["income"]["recoveries"] =
        json!([{"id":"recovery","expenseId":"charge","amount":"1","source":pending()}]);
    invalid["income"]["expenses"][0]["includedInNetIncome"] = json!(false);
    assert!(refused(invalid), "recuperação de despesa não deduzida dobraria a renda");
    for field in ["expenses", "recoveries"] {
        let mut missing = wire();
        missing["income"].as_object_mut().unwrap().remove(field);
        assert!(refused(missing), "ausência de {field} não é lista vazia");
    }
    let mut unknown = wire();
    unknown["income"]["monthlyFlows"] = json!(["1000"]);
    assert!(refused(unknown), "campo desconhecido");
}

#[test]
fn stabilization_comes_only_from_an_explicit_declaration_never_from_the_numbers() {
    let mut input = wire();
    input["income"]["rentSource"] = declared();
    input["income"]["vacancySource"] = declared();
    input["income"]["defaultSource"] = declared();
    input["capitalizationRate"]["source"] = declared();
    let undemonstrated = run(input.clone());
    assert_eq!(undemonstrated.value.amount, "200000", "o valor sai mesmo sem estabilização");
    assert!(undemonstrated.refusals.contains(&Refusal::StabilizationNotDemonstrated));
    assert_eq!(undemonstrated.pending_premises, ["stabilization"]);
    input["stabilization"] = declared();
    let demonstrated = run(input);
    assert!(!demonstrated.refusals.contains(&Refusal::StabilizationNotDemonstrated));
    assert!(!demonstrated.refusals.contains(&Refusal::PendingPremises));
    assert_eq!(demonstrated.refusals, [Refusal::ContractNotQualified]);
    assert!(!demonstrated.adoption_eligible, "R2 nunca habilita adoção");
}

#[test]
fn pending_premises_are_listed_by_path_and_refuse_adoption_without_hiding_the_value() {
    let mut input = wire();
    input["income"]["expenses"] =
        json!([expense("maintenance", "owner_expense", "100", "owner", true)]);
    input["income"]["recoveries"] =
        json!([{"id":"refund","expenseId":"maintenance","amount":"10","source":pending()}]);
    let valuation = run(input);
    assert_eq!(
        valuation.pending_premises,
        [
            "rent",
            "vacancy",
            "default",
            "stabilization",
            "capitalizationRate",
            "expense:maintenance",
            "recovery:refund"
        ]
    );
    assert!(valuation.refusals.contains(&Refusal::PendingPremises));
    assert_eq!(valuation.value.amount, "182000");
}
