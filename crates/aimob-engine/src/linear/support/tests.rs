use super::Sealed;

#[test]
fn contrato_e_politica_selados_conferem_com_o_manifesto() {
    let sealed = Sealed::load().expect("documentos selados");
    assert_eq!(sealed.contract_hash().len(), 64);
    assert_eq!(sealed.leverage_multiplier(), 2.0);
    assert_eq!(sealed.leverage_comparison(), "greater_than");
    assert_eq!(sealed.maximum_hull_dimensions(), 3);
    assert_eq!(sealed.maximum_neighbor_dimensions(), 5);
    assert_eq!(sealed.policy_reference()["extends"], "statistical-policy");
}
