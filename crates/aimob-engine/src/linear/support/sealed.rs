//! Contrato de suporte e extensão da política estatística, selados por hash e pelo manifesto.
//!
//! O multiplicador de triagem da alavancagem pertence à política; a tolerância geométrica e os
//! limites de dimensão pertencem ao contrato. Nenhum dos dois reaproveita o perfil normativo.
use super::{geometry::Limits, simplex};
use crate::assurance::assurance_hash;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const CONTRACT: &str =
    include_str!("../../../../../assurance/contracts/multivariate_support/1.1.0.json");
const HISTORICAL_CONTRACT: &str =
    include_str!("../../../../../assurance/contracts/multivariate_support/1.0.0.json");
const POLICY: &str =
    include_str!("../../../../../assurance/policies/support-screening-policy/1.0.0.json");
const MANIFEST: &str = include_str!("../../../../../assurance/manifest.json");

/// Contrato de suporte que a entrada declara.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub version: String,
    pub sha256: String,
}

impl Contract {
    fn of(document: &str) -> Self {
        let document: Value = serde_json::from_str(document).expect("contrato de suporte");
        let text = |key: &str| document[key].as_str().expect("contrato de suporte").to_owned();
        Self { version: text("contractVersion"), sha256: text("contractHash") }
    }
}

/// Contrato vigente: pertença por programação linear além dos limites das facetas (#38).
pub fn contract() -> Contract {
    Contract::of(CONTRACT)
}

/// Texto do contrato que a entrada declara. Sem declaração vale o 1.0.0, o único de quando as
/// entradas não a traziam: elas reproduzem o bloco e o hash com que foram seladas.
fn contract_text(reference: Option<&Contract>) -> Result<&'static str, String> {
    [CONTRACT, HISTORICAL_CONTRACT]
        .into_iter()
        .find(|text| *reference.unwrap_or(&Contract::of(HISTORICAL_CONTRACT)) == Contract::of(text))
        .ok_or_else(|| "Contrato de suporte com versão ou hash divergente.".into())
}

pub fn validate(reference: Option<&Contract>) -> Result<(), String> {
    contract_text(reference).map(|_| ())
}

#[derive(Clone, Debug)]
pub struct Sealed {
    contract: Value,
    policy: Value,
}

/// Confere o hash embutido (campo `field` excluído) e a entrada `entry` do manifesto.
fn verify(text: &str, field: &str, entry: &str) -> Result<Value, String> {
    let document: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut unsigned = document.clone();
    unsigned.as_object_mut().ok_or("Documento selado deve ser objeto.")?.remove(field);
    let hash = assurance_hash(&unsigned).map_err(|e| e.to_string())?;
    if document[field].as_str() != Some(hash.as_str()) {
        return Err(format!("Hash divergente em {entry}."));
    }
    let manifest: Value = serde_json::from_str(MANIFEST).map_err(|e| e.to_string())?;
    if manifest["entries"][entry]["documentHash"].as_str() != Some(hash.as_str()) {
        return Err(format!("{entry} não autorizado pelo manifesto."));
    }
    Ok(document)
}

impl Sealed {
    pub fn load(reference: Option<&Contract>) -> Result<Self, String> {
        let text = contract_text(reference)?;
        let entry = format!("support-contract:multivariate_support@{}", Contract::of(text).version);
        let contract = verify(text, "contractHash", &entry)?;
        let policy = verify(POLICY, "policyHash", "support-screening-policy@1.0.0")?;
        let sealed = Self { contract, policy };
        if sealed.leverage_comparison() != "greater_than"
            || !(sealed.leverage_multiplier().is_finite() && sealed.leverage_multiplier() > 0.0)
        {
            return Err("Referência de alavancagem inválida na política.".into());
        }
        Ok(sealed)
    }

    pub fn contract_hash(&self) -> &str {
        self.contract["contractHash"].as_str().unwrap_or_default()
    }

    pub fn policy_hash(&self) -> &str {
        self.policy["policyHash"].as_str().unwrap_or_default()
    }

    pub fn contract_reference(&self) -> Value {
        json!({"contract_id":self.contract["contractId"],"contract_version":self.contract["contractVersion"],
            "contract_hash":self.contract_hash(),"normalization":self.contract["normalization"],
            "limits":self.contract["limits"]})
    }

    pub fn policy_reference(&self) -> Value {
        let rule = &self.policy["thresholds"]["leverageReference"];
        let source = self.policy["sources"]
            .as_array()
            .and_then(|s| s.iter().find(|s| s["id"] == rule["sourceId"]))
            .map(|s| s["provenance"].clone());
        json!({"policy_id":self.policy["policyId"],"policy_version":self.policy["policyVersion"],
            "policy_hash":self.policy_hash(),"extends":self.policy["extends"],
            "classification":self.policy["classification"],"label":self.policy["label"],
            "source_id":rule["sourceId"],"provenance":source,"application":rule["application"]})
    }

    pub fn leverage_multiplier(&self) -> f64 {
        self.policy["thresholds"]["leverageReference"]["multiplier"].as_f64().unwrap_or(f64::NAN)
    }

    pub fn leverage_comparison(&self) -> &str {
        self.policy["thresholds"]["leverageReference"]["comparison"].as_str().unwrap_or_default()
    }

    fn count(&self, key: &str) -> usize {
        self.contract["limits"][key].as_u64().unwrap_or(0) as usize
    }

    fn numeric(&self, key: &str) -> f64 {
        self.contract["numeric"][key].as_f64().unwrap_or(f64::NAN)
    }

    pub fn tolerance(&self) -> f64 {
        self.numeric("geometryAbsoluteTolerance")
    }

    pub fn maximum_neighbor_dimensions(&self) -> usize {
        self.count("maximumNeighborDimensions")
    }

    pub fn neighbor_count(&self) -> usize {
        self.count("neighborCount")
    }

    /// Tolerâncias e limites do envoltório num estrato de `dimensions` dimensões numéricas.
    pub fn limits(&self, dimensions: usize) -> Limits {
        let linear_programming = self.contract["hull"]["methods"]["linear_programming"].is_object();
        // O 1.0.0, que só tinha facetas, chamava de limite do envoltório o limite delas.
        let [facet_dimensions, facet_points, facet_points_3d] = if linear_programming {
            ["maximumFacetDimensions", "maximumFacetPoints", "maximumFacetPoints3d"]
        } else {
            ["maximumHullDimensions", "maximumHullPoints", "maximumHullPoints3d"]
        };
        Limits {
            tolerance: self.tolerance(),
            rank_tolerance: self.numeric("affineRankRelativeTolerance"),
            // As facetas só são implementadas até três dimensões, seja qual for o contrato.
            maximum_facet_dimensions: self.count(facet_dimensions).min(3),
            maximum_facet_points: self.count(if dimensions >= 3 {
                facet_points_3d
            } else {
                facet_points
            }),
            linear_programming: linear_programming.then(|| simplex::PivotLimits {
                reduced_cost_tolerance: self.numeric("reducedCostTolerance"),
                pivot_tolerance: self.numeric("pivotTolerance"),
                maximum_pivots: self.count("maximumPivots"),
            }),
        }
    }
}
