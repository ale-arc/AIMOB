//! Aritmética racional privada do DCF mensal (política `income-monthly-rational-dcf@1.0.0`).
//!
//! Recuperada de `aimob-privado@85cf6cf5` (`financial/income/dcf_numeric.rs`) e conferida contra
//! a decisão canônica: fluxos, fatores e valores presentes são racionais exatos sobre inteiros de
//! precisão arbitrária, e as aproximações publicadas nunca determinam o total. A taxa anual é
//! levada ao mês pela raiz duodécima em grade inteira de 80 casas, com desigualdades exatas; o
//! intervalo da raiz é propagado ao fator, ao valor presente e ao total. Diferenças em relação à
//! origem: frações sem redução por MDC (o resto e a comparação são exatos sem ela), potências e
//! somas incrementais (Horner) em vez de uma potência por mês, e orçamento de bits maior, porque
//! o total soma partes com denominadores distintos.
use super::{Result, invalid};
use num_bigint::{BigInt, BigUint, Sign as BigSign};
use num_integer::Integer;
use num_traits::{One, Signed, Zero};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// Orçamento de bits por intermediário, conferido antes de cada produto.
pub const MAX_BITS: u64 = 1 << 22;
/// Casas da grade inteira em que a raiz duodécima da taxa anual é cercada.
pub const ROOT_SCALE: u32 = 80;
/// Maior escala de um decimal publicado.
const DECIMAL_PLACES: u32 = 28;

fn ten(power: u32) -> BigInt {
    num_traits::pow(BigInt::from(10), power as usize)
}

fn exceeds() -> crate::EngineError {
    invalid("O DCF excedeu o orçamento de bits de um intermediário; nenhum valor é imputado.")
}

fn product(left: &BigInt, right: &BigInt) -> Result<BigInt> {
    if left.bits().saturating_add(right.bits()) > MAX_BITS {
        return Err(exceeds());
    }
    Ok(left * right)
}

/// Racional `n / d`, com `d > 0`, sem redução obrigatória.
#[derive(Clone, Debug)]
pub struct Fraction {
    n: BigInt,
    d: BigInt,
}

impl Fraction {
    fn new(n: BigInt, d: BigInt) -> Result<Self> {
        if d.is_zero() {
            return Err(invalid("O DCF recusa divisão por zero."));
        }
        if n.bits() > MAX_BITS || d.bits() > MAX_BITS {
            return Err(exceeds());
        }
        Ok(if d.is_negative() { Self { n: -n, d: -d } } else { Self { n, d } })
    }

    pub fn decimal(value: Decimal) -> Self {
        let value = value.normalize();
        Self { n: BigInt::from(value.mantissa()), d: ten(value.scale()) }
    }

    pub fn zero() -> Self {
        Self { n: BigInt::zero(), d: BigInt::one() }
    }

    pub fn one() -> Self {
        Self { n: BigInt::one(), d: BigInt::one() }
    }

    pub fn is_zero(&self) -> bool {
        self.n.is_zero()
    }

    pub fn is_negative(&self) -> bool {
        self.n.is_negative()
    }

    pub fn add(&self, right: &Self) -> Result<Self> {
        if self.d == right.d {
            return Self::new(&self.n + &right.n, self.d.clone());
        }
        Self::new(
            product(&self.n, &right.d)? + product(&right.n, &self.d)?,
            product(&self.d, &right.d)?,
        )
    }

    pub fn sub(&self, right: &Self) -> Result<Self> {
        self.add(&Self { n: -&right.n, d: right.d.clone() })
    }

    pub fn mul(&self, right: &Self) -> Result<Self> {
        Self::new(product(&self.n, &right.n)?, product(&self.d, &right.d)?)
    }

    pub fn div(&self, right: &Self) -> Result<Self> {
        Self::new(product(&self.n, &right.d)?, product(&self.d, &right.n)?)
    }

    fn compare(&self, right: &Self) -> Result<Ordering> {
        Ok(product(&self.n, &right.d)?.cmp(&product(&right.n, &self.d)?))
    }

    /// Coeficiente inteiro em `places` casas, meio para longe do zero.
    fn rounded(&self, places: u32) -> Result<BigInt> {
        let (quotient, remainder) = product(&self.n.abs(), &ten(places))?.div_rem(&self.d);
        let quotient = if remainder * 2u8 >= self.d { quotient + BigInt::one() } else { quotient };
        Ok(if self.is_negative() { -quotient } else { quotient })
    }

    /// Coeficiente exato em 28 casas, quando o racional termina nelas.
    fn terminating(&self) -> Result<Option<BigInt>> {
        let (quotient, remainder) = product(&self.n, &ten(DECIMAL_PLACES))?.div_rem(&self.d);
        Ok(remainder.is_zero().then_some(quotient))
    }

    /// `|self − coefficient·10^-places| ≤ 10^-tolerance`, em inteiros.
    fn within(&self, coefficient: &BigInt, places: u32, tolerance: u32) -> Result<bool> {
        let distance = (product(&self.n, &ten(places))? - product(coefficient, &self.d)?).abs();
        Ok(product(&distance, &ten(tolerance))? <= product(&self.d, &ten(places))?)
    }
}

/// Texto decimal canônico de `coefficient·10^-places`, conferido no domínio de 96 bits/28 casas.
fn text(coefficient: &BigInt, places: u32) -> Result<String> {
    let mut digits = coefficient.abs().to_string();
    if places > 0 {
        while digits.len() <= places as usize {
            digits.insert(0, '0');
        }
        digits.insert(digits.len() - places as usize, '.');
        let trimmed = digits.trim_end_matches('0').trim_end_matches('.');
        digits = trimmed.to_string();
    }
    if coefficient.is_negative() {
        digits.insert(0, '-');
    }
    crate::financial::decimal::parse(&digits).map(|value| value.to_string()).map_err(|_| {
        invalid("O DCF recusa valor não representável em decimal de 96 bits/28 casas.")
    })
}

/// Racional cercado: ponto e limites exatos; `exact` quando não há raiz irracional.
#[derive(Clone, Debug)]
pub struct Interval {
    pub point: Fraction,
    pub lower: Fraction,
    pub upper: Fraction,
    pub exact: bool,
}

impl Interval {
    pub fn exact(value: Fraction) -> Self {
        Self { point: value.clone(), lower: value.clone(), upper: value, exact: true }
    }

    pub fn add(&self, right: &Self) -> Result<Self> {
        Ok(Self {
            point: self.point.add(&right.point)?,
            lower: self.lower.add(&right.lower)?,
            upper: self.upper.add(&right.upper)?,
            exact: self.exact && right.exact,
        })
    }

    /// Produto por um valor exato, trocando os limites quando ele é negativo.
    pub fn scale(&self, value: &Fraction) -> Result<Self> {
        let (lower, upper) = if value.is_negative() {
            (&self.upper, &self.lower)
        } else {
            (&self.lower, &self.upper)
        };
        Ok(Self {
            point: self.point.mul(value)?,
            lower: lower.mul(value)?,
            upper: upper.mul(value)?,
            exact: self.exact,
        })
    }

    /// Produto por um intervalo não negativo. Com o fator não negativo, cada limite sai do sinal
    /// do limite correspondente, sem comparar candidatos: a comparação de racionais longos
    /// dobraria os bits do intermediário.
    pub fn mul_nonnegative(&self, right: &Self) -> Result<Self> {
        if right.lower.is_negative() {
            return Err(invalid("O fator do produto deveria ser não negativo."));
        }
        let lower = if self.lower.is_negative() { &right.upper } else { &right.lower };
        let upper = if self.upper.is_negative() { &right.lower } else { &right.upper };
        Ok(Self {
            point: self.point.mul(&right.point)?,
            lower: self.lower.mul(lower)?,
            upper: self.upper.mul(upper)?,
            exact: self.exact && right.exact,
        })
    }

    /// Quociente por um intervalo cujo limite inferior é certificadamente positivo: só então a
    /// equação tem solução única. Recusa em vez de dividir por um denominador sem sinal sustentado.
    pub fn div_positive(&self, right: &Self) -> Result<Self> {
        if right.lower.is_negative() || right.lower.is_zero() {
            return Err(invalid(
                "O denominador não é certificadamente positivo: a equação não tem solução única.",
            ));
        }
        let lower = if self.lower.is_negative() { &right.lower } else { &right.upper };
        let upper = if self.upper.is_negative() { &right.upper } else { &right.lower };
        Ok(Self {
            point: self.point.div(&right.point)?,
            lower: self.lower.div(lower)?,
            upper: self.upper.div(upper)?,
            exact: self.exact && right.exact,
        })
    }

    /// Igualdade exata dos pontos, sem arredondamento.
    pub fn same_point(&self, right: &Self) -> Result<bool> {
        Ok(self.point.compare(&right.point)? == Ordering::Equal)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Sign {
    Positive,
    Zero,
    Negative,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Representation {
    /// Racional exato que termina em até 28 casas: publicado sem erro.
    ExactTerminating,
    /// Racional exato que não termina: arredondado meio para longe do zero.
    RoundedDecimal,
    /// Racional cercado pela raiz da taxa anual: erro limitado pela tolerância selada.
    AlgebraicBracket,
}

/// Grandeza publicada: valor, apresentação, sinal sustentado e limite de erro absoluto.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Published {
    pub amount: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display2: Option<String>,
    pub sign: Sign,
    pub representation: Representation,
    pub absolute_error_bound: String,
}

/// Tipo da grandeza publicada: casas, tolerância e apresentação.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    /// Dinheiro: 8 casas, tolerância 1e-8, apresentação em centavos.
    Money,
    /// Fator de desconto: 24 casas, tolerância 1e-20.
    Factor,
    /// Taxa convertida: 28 casas, tolerância 1e-20.
    Rate,
}

impl Kind {
    fn places(self) -> u32 {
        match self {
            Self::Money => 8,
            Self::Factor => 24,
            Self::Rate => 28,
        }
    }

    fn tolerance(self) -> u32 {
        match self {
            Self::Money => 8,
            Self::Factor | Self::Rate => 20,
        }
    }
}

fn unit(places: u32, digit: char) -> String {
    format!("0.{}{digit}", "0".repeat(places as usize - 1))
}

fn cents(coefficient: &BigInt) -> String {
    let negative = coefficient.is_negative() && !coefficient.is_zero();
    let (whole, fraction) = coefficient.abs().div_rem(&BigInt::from(100));
    format!("{}{whole}.{fraction:0>2}", if negative { "-" } else { "" })
}

/// Publica o intervalo: valor exato quando termina, senão arredondado do racional original;
/// recusa quando o intervalo não sustenta sinal, centavo ou tolerância, sem imputar zero.
pub fn publish(interval: &Interval, kind: Kind) -> Result<Published> {
    let places = kind.places();
    let exact = interval
        .point
        .terminating()?
        .filter(|coefficient| text(coefficient, DECIMAL_PLACES).is_ok());
    let (coefficient, at, terminating) = match exact {
        Some(exact) => (exact, DECIMAL_PLACES, true),
        None => (interval.point.rounded(places)?, places, false),
    };
    if coefficient.is_zero() && !interval.point.is_zero() {
        return Err(invalid(
            "O DCF recusa valor não nulo publicado como zero por perda de precisão.",
        ));
    }
    let tolerance = kind.tolerance();
    if !interval.lower.within(&coefficient, at, tolerance)?
        || !interval.upper.within(&coefficient, at, tolerance)?
    {
        return Err(invalid("O intervalo do DCF não sustenta a tolerância absoluta selada."));
    }
    let zero = Fraction::zero();
    let sign = if interval.lower.is_zero() && interval.upper.is_zero() {
        Sign::Zero
    } else if interval.lower.compare(&zero)? == Ordering::Greater {
        Sign::Positive
    } else if interval.upper.compare(&zero)? == Ordering::Less {
        Sign::Negative
    } else {
        return Err(invalid("O intervalo do DCF não sustenta o sinal; nenhum zero é imputado."));
    };
    let display2 = match kind {
        Kind::Money => {
            let lower = interval.lower.rounded(2)?;
            if lower != interval.upper.rounded(2)? {
                return Err(invalid("O intervalo do DCF não sustenta um centavo único."));
            }
            Some(cents(&lower))
        }
        Kind::Factor | Kind::Rate => None,
    };
    let (representation, error) = match (interval.exact, terminating) {
        (true, true) => (Representation::ExactTerminating, "0".to_string()),
        // Meia unidade da última casa; em 28 casas ela não cabe no decimal publicado, e o limite
        // declarado passa a ser a unidade inteira, que a contém.
        (true, false) if places < DECIMAL_PLACES => {
            (Representation::RoundedDecimal, unit(places + 1, '5'))
        }
        (true, false) => (Representation::RoundedDecimal, unit(places, '1')),
        (false, _) => (Representation::AlgebraicBracket, unit(tolerance, '1')),
    };
    Ok(Published {
        amount: text(&coefficient, at)?,
        display2,
        sign,
        representation,
        absolute_error_bound: error,
    })
}

/// Crescimento mensal `1 + i` como fração `numerator/denominator`.
#[derive(Clone, Debug)]
struct Growth {
    numerator: BigInt,
    denominator: BigInt,
}

impl Growth {
    /// Crescimento em termos mínimos, para que as potências não carreguem fatores comuns.
    fn of(value: &Fraction) -> Self {
        let common = value.n.gcd(&value.d);
        Self { numerator: &value.n / &common, denominator: &value.d / &common }
    }

    fn fraction(&self) -> Fraction {
        Fraction { n: self.numerator.clone(), d: self.denominator.clone() }
    }
}

/// Crescimento mensal cercado: ponto e limites, exato para taxa mensal ou raiz exata.
#[derive(Clone, Debug)]
pub struct MonthlyGrowth {
    point: Growth,
    lower: Growth,
    upper: Growth,
    pub exact: bool,
}

impl MonthlyGrowth {
    /// Crescimento mensal de uma taxa efetiva mensal `i`: `1 + i`, exato.
    pub fn monthly(rate: Decimal) -> Result<Self> {
        let growth = Fraction::one().add(&Fraction::decimal(rate))?;
        if growth.compare(&Fraction::zero())? != Ordering::Greater {
            return Err(invalid("O desconto exige taxa estritamente maior que −100%."));
        }
        let growth = Growth::of(&growth);
        Ok(Self { point: growth.clone(), lower: growth.clone(), upper: growth, exact: true })
    }

    /// Crescimento mensal equivalente a uma taxa efetiva anual `a`: raiz duodécima de `1 + a`,
    /// cercada na grade de 80 casas por `l^12 ≤ (1+a)·10^960 < (l+1)^12`.
    pub fn annual(rate: Decimal) -> Result<Self> {
        let annual = Fraction::one().add(&Fraction::decimal(rate))?;
        if annual.compare(&Fraction::zero())? != Ordering::Greater {
            return Err(invalid("O desconto exige taxa estritamente maior que −100%."));
        }
        let grid = ten(ROOT_SCALE);
        let scaled = product(&annual.n, &num_traits::pow(grid.clone(), 12))?;
        let floor = scaled.div_floor(&annual.d);
        let root = BigInt::from_biguint(
            BigSign::Plus,
            floor.to_biguint().unwrap_or_else(BigUint::zero).nth_root(12),
        );
        let exact = product(&num_traits::pow(root.clone(), 12), &annual.d)? == scaled;
        let lower = Growth::of(&Fraction::new(root.clone(), grid.clone())?);
        if exact {
            return Ok(Self { point: lower.clone(), lower: lower.clone(), upper: lower, exact });
        }
        let upper = Growth { numerator: &root + 1u8, denominator: grid.clone() };
        let point = Growth { numerator: root * 2u8 + 1u8, denominator: grid * 2u8 };
        Ok(Self { point, lower, upper, exact })
    }

    /// Taxa mensal efetiva equivalente, `g − 1`, cercada.
    pub fn monthly_rate(&self) -> Result<Interval> {
        let one = Fraction::one();
        Ok(Interval {
            point: self.point.fraction().sub(&one)?,
            lower: self.lower.fraction().sub(&one)?,
            upper: self.upper.fraction().sub(&one)?,
            exact: self.exact,
        })
    }

    /// Taxa anual efetiva equivalente, `g^12 − 1`, cercada.
    pub fn annual_rate(&self) -> Result<Interval> {
        let annual = |growth: &Growth| -> Result<Fraction> {
            let power = growth.fraction();
            let mut value = Fraction::one();
            for _ in 0..12 {
                value = value.mul(&power)?;
            }
            value.sub(&Fraction::one())
        };
        Ok(Interval {
            point: annual(&self.point)?,
            lower: annual(&self.lower)?,
            upper: annual(&self.upper)?,
            exact: self.exact,
        })
    }
}

/// Potências `g^k` correntes de um crescimento, e a soma de Horner dos fluxos descontados
/// separada por sinal: `Σ c_k·d^k·n^(K−k)`, cujo denominador é `n^K·10^S`.
#[derive(Clone, Debug)]
struct Track {
    growth: Growth,
    numerator_power: BigInt,
    denominator_power: BigInt,
    positive: BigInt,
    negative: BigInt,
}

impl Track {
    fn new(growth: Growth) -> Self {
        Self {
            growth,
            numerator_power: BigInt::one(),
            denominator_power: BigInt::one(),
            positive: BigInt::zero(),
            negative: BigInt::zero(),
        }
    }

    fn advance(&mut self) -> Result<()> {
        self.numerator_power = product(&self.numerator_power, &self.growth.numerator)?;
        self.denominator_power = product(&self.denominator_power, &self.growth.denominator)?;
        self.positive = product(&self.positive, &self.growth.numerator)?;
        self.negative = product(&self.negative, &self.growth.numerator)?;
        Ok(())
    }

    fn factor(&self) -> Fraction {
        Fraction { n: self.denominator_power.clone(), d: self.numerator_power.clone() }
    }

    fn accumulate(&mut self, cash: &BigInt) -> Result<()> {
        let term = product(cash, &self.denominator_power)?;
        if cash.is_negative() {
            self.negative += term;
        } else {
            self.positive += term;
        }
        Ok(())
    }

    fn sum(&self, positive: bool, scale: &BigInt) -> Result<Fraction> {
        let numerator = if positive { &self.positive } else { &self.negative };
        Fraction::new(numerator.clone(), product(&self.numerator_power, scale)?)
    }
}

/// Uma linha descontada: fator e valor presente cercados.
pub struct Discounted {
    pub factor: Interval,
    pub present_value: Interval,
}

/// Desconto mensal de uma sequência de fluxos nos expoentes `0..=K`, em ordem.
pub struct Discounter {
    point: Track,
    lower: Track,
    upper: Track,
    exact: bool,
    exponent: u32,
    scale: u32,
    last: Option<Interval>,
}

impl Discounter {
    /// Os fluxos são levados à escala comum de 28 casas, a maior de um decimal admitido.
    pub fn new(growth: &MonthlyGrowth) -> Self {
        let scale = DECIMAL_PLACES;
        Self {
            point: Track::new(growth.point.clone()),
            lower: Track::new(growth.lower.clone()),
            upper: Track::new(growth.upper.clone()),
            exact: growth.exact,
            exponent: 0,
            scale,
            last: None,
        }
    }

    fn tracks(&mut self) -> [&mut Track; 3] {
        [&mut self.point, &mut self.lower, &mut self.upper]
    }

    fn integer(&self, cash: Decimal) -> Result<BigInt> {
        let cash = cash.normalize();
        if cash.scale() > self.scale {
            return Err(invalid("Fluxo do DCF com mais casas que a escala comum declarada."));
        }
        product(&BigInt::from(cash.mantissa()), &ten(self.scale - cash.scale()))
    }

    /// Fator e valor presente no expoente atual; o fator do maior crescimento é o limite inferior.
    fn line(&self, cash: &Fraction) -> Result<Discounted> {
        let factor = Interval {
            point: self.point.factor(),
            lower: self.upper.factor(),
            upper: self.lower.factor(),
            exact: self.exact,
        };
        let present_value = factor.scale(cash)?;
        Ok(Discounted { factor, present_value })
    }

    /// Desconta o fluxo do expoente `exponent`, que deve ser o seguinte ao último descontado.
    pub fn discount(&mut self, exponent: u32, cash: Decimal) -> Result<Discounted> {
        if exponent != self.exponent {
            return Err(invalid(
                "O DCF desconta os expoentes do cronograma em ordem, sem lacunas.",
            ));
        }
        let integer = self.integer(cash)?;
        for track in self.tracks() {
            track.accumulate(&integer)?;
        }
        let line = self.line(&Fraction::decimal(cash))?;
        self.last = Some(line.factor.clone());
        self.exponent += 1;
        for track in self.tracks() {
            track.advance()?;
        }
        Ok(line)
    }

    /// Fator do último expoente descontado aplicado a um valor exato (o residual, realizado no
    /// mesmo instante do último fluxo e separado dele).
    pub fn at_last(&self, value: &Fraction) -> Result<Discounted> {
        let factor = self
            .last
            .clone()
            .ok_or_else(|| invalid("O residual exige ao menos um fluxo descontado."))?;
        let present_value = factor.scale(value)?;
        Ok(Discounted { factor, present_value })
    }

    /// Soma dos fluxos descontados, calculada sobre os racionais originais.
    pub fn total(&self) -> Result<Interval> {
        // Após o último fluxo as potências avançaram um mês: o denominador comum é n^(K+1), e
        // cada termo foi multiplicado por n uma vez a mais, o que se cancela.
        let scale = ten(self.scale);
        let sum = |track: &Track| -> Result<Fraction> {
            track.sum(true, &scale)?.add(&track.sum(false, &scale)?)
        };
        Ok(Interval {
            point: sum(&self.point)?,
            lower: self.upper.sum(true, &scale)?.add(&self.lower.sum(false, &scale)?)?,
            upper: self.lower.sum(true, &scale)?.add(&self.upper.sum(false, &scale)?)?,
            exact: self.exact,
        })
    }
}
