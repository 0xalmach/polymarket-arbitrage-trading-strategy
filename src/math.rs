//! Small numeric toolkit: normal CDF, binary-option fair value, Kelly sizing and a
//! deterministic RNG. Dependency-free so results are reproducible everywhere.

/// Standard normal CDF Φ(x), via a high-precision `erf` (|error| < 1.2e-7).
pub fn norm_cdf(x: f64) -> f64 {
    0.5 * (1.0 + erf(x / std::f64::consts::SQRT_2))
}

/// Error function (Numerical Recipes `erfc` Chebyshev approximation).
pub fn erf(x: f64) -> f64 {
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.5 * z);
    let r = t
        * (-z * z - 1.265_512_23
            + t * (1.000_023_68
                + t * (0.374_091_96
                    + t * (0.096_784_18
                        + t * (-0.186_288_06
                            + t * (0.278_868_07
                                + t * (-1.135_203_98
                                    + t * (1.488_515_87
                                        + t * (-0.822_152_23 + t * 0.170_872_77)))))))))
            .exp();
    if x >= 0.0 {
        1.0 - r
    } else {
        r - 1.0
    }
}

/// Seconds in a (365-day) year, used to convert annualised volatility.
pub const SECONDS_PER_YEAR: f64 = 365.0 * 24.0 * 3600.0;

/// Risk-neutral probability that a GBM price ends **above** `strike`:
///
/// `P(S_T > K) = Φ(d₂)`, `d₂ = (ln(S/K) − σ²τ/2) / (σ√τ)`
///
/// * `spot`, `strike` – current and reference price
/// * `sigma_annual` – annualised volatility (e.g. 0.55 for 55 %)
/// * `secs_left` – time to expiry in seconds
pub fn prob_above(spot: f64, strike: f64, sigma_annual: f64, secs_left: f64) -> f64 {
    if secs_left <= 0.0 || sigma_annual <= 0.0 {
        return if spot > strike {
            1.0
        } else if spot < strike {
            0.0
        } else {
            0.5
        };
    }
    let tau = secs_left / SECONDS_PER_YEAR;
    let vol = sigma_annual * tau.sqrt();
    let d2 = ((spot / strike).ln() - 0.5 * vol * vol) / vol;
    norm_cdf(d2)
}

/// Kelly fraction for buying a binary share at `price` when the true win
/// probability is `prob`: `f* = (q − p) / (1 − p)`. Clamped to `[0, 1]`.
pub fn kelly_binary(prob: f64, price: f64) -> f64 {
    if price <= 0.0 || price >= 1.0 {
        return 0.0;
    }
    ((prob - price) / (1.0 - price)).clamp(0.0, 1.0)
}

/// Round to the nearest tick (Polymarket default tick = 0.01).
pub fn round_to_tick(x: f64, tick: f64) -> f64 {
    (x / tick).round() * tick
}

/// SplitMix64 – tiny, fast, deterministic RNG for simulations.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    pub fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Standard normal via Box–Muller.
    pub fn normal(&mut self) -> f64 {
        let u1 = self.uniform().max(f64::MIN_POSITIVE);
        let u2 = self.uniform();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cdf_known_values() {
        assert!((norm_cdf(0.0) - 0.5).abs() < 1e-7);
        assert!((norm_cdf(1.96) - 0.975_002).abs() < 1e-5);
        assert!((norm_cdf(-1.0) - 0.158_655).abs() < 1e-5);
    }

    #[test]
    fn prob_above_is_half_at_the_money_short_dated() {
        let p = prob_above(100_000.0, 100_000.0, 0.5, 60.0);
        assert!((p - 0.5).abs() < 1e-3);
    }

    #[test]
    fn prob_above_monotone_in_spot() {
        let lo = prob_above(99_900.0, 100_000.0, 0.5, 300.0);
        let hi = prob_above(100_100.0, 100_000.0, 0.5, 300.0);
        assert!(lo < 0.5 && hi > 0.5);
    }

    #[test]
    fn kelly_examples() {
        assert_eq!(kelly_binary(0.5, 0.6), 0.0); // negative edge
        assert!((kelly_binary(0.7, 0.5) - 0.4).abs() < 1e-12);
    }

    #[test]
    fn rng_is_deterministic() {
        let a: Vec<u64> = (0..5)
            .scan(Rng::new(7), |r, _| Some(r.next_u64()))
            .collect();
        let b: Vec<u64> = (0..5)
            .scan(Rng::new(7), |r, _| Some(r.next_u64()))
            .collect();
        assert_eq!(a, b);
    }

    #[test]
    fn normal_has_unit_variance() {
        let mut r = Rng::new(42);
        let n = 200_000;
        let xs: Vec<f64> = (0..n).map(|_| r.normal()).collect();
        let mean = xs.iter().sum::<f64>() / n as f64;
        let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64;
        assert!(mean.abs() < 0.01, "mean {mean}");
        assert!((var - 1.0).abs() < 0.02, "var {var}");
    }
}
