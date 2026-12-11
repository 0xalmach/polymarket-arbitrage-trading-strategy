//! # Strategy 5: Reward-aware market making (Avellaneda–Stoikov on a [0, 1] book)
//!
//! Makers on Polymarket pay **no fees**, earn the spread, and are paid daily
//! **liquidity rewards** for resting orders close to the midpoint. The edge is
//! not a single trade but a steady income stream, and the main risk is
//! **inventory**: a maker that keeps getting hit on one side ends up with a
//! large directional bet.
//!
//! Quotes follow Avellaneda–Stoikov (2008):
//!
//! * reservation price `r = m − q·γ·σ²·τ`
//! * optimal total spread `δ = γσ²τ + (2/γ)·ln(1 + γ/k)`
//! * `bid = r − δ/2`, `ask = r + δ/2`, snapped to the tick, clamped to `[tick, 1 − tick]`
//!
//! and are kept inside the market's reward band so they keep scoring. The reward
//! score implements Polymarket's published formula
//! (docs.polymarket.com/market-makers/liquidity-rewards):
//!
//! * per order `S(v, s) = ((v − s)/v)² · b`
//! * `Q_one = Σ S·bid_size`, `Q_two = Σ S·ask_size`
//! * `Q_min = max(min(Q_one, Q_two), max(Q_one/c, Q_two/c))` if mid ∈ [0.10, 0.90],
//!   otherwise `min(Q_one, Q_two)` (two-sided only).

use crate::math::{round_to_tick, Rng};

#[derive(Clone, Copy, Debug)]
pub struct RewardParams {
    /// Max qualifying distance from mid, in price units (3 ¢ → 0.03).
    pub max_spread: f64,
    /// Minimum qualifying order size, in shares.
    pub min_size: f64,
    /// Single-sided discount factor `c` (3.0 in the docs).
    pub c: f64,
    /// Market multiplier `b`.
    pub b: f64,
}

impl Default for RewardParams {
    fn default() -> Self {
        Self {
            max_spread: 0.03,
            min_size: 100.0,
            c: 3.0,
            b: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// Risk aversion γ.
    pub gamma: f64,
    /// Volatility of the mid in probability units per √second.
    pub sigma: f64,
    /// Order-arrival decay `k` (fills/sec fall as `A·e^(−k·distance)`).
    pub k: f64,
    /// Planning horizon τ in seconds.
    pub horizon_secs: f64,
    pub tick: f64,
    /// Shares per quote (one "lot").
    pub order_size: f64,
    /// Hard inventory cap in lots; the side that would breach it is pulled.
    pub max_inventory_lots: f64,
    /// If true, apply inventory skew (A–S). If false, quote symmetrically (naive).
    pub skew: bool,
    pub reward: RewardParams,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            gamma: 0.5,
            sigma: 0.0015,
            k: 150.0,
            horizon_secs: 3_600.0,
            tick: 0.01,
            order_size: 100.0,
            max_inventory_lots: 10.0,
            skew: true,
            reward: RewardParams::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quote {
    pub reservation: f64,
    pub half_spread: f64,
    /// `None` when that side is pulled because of the inventory cap.
    pub bid: Option<f64>,
    pub ask: Option<f64>,
    pub size: f64,
}

/// Compute two-sided quotes for the current `mid` and `inventory` (in shares).
pub fn quote(mid: f64, inventory: f64, cfg: &Config) -> Quote {
    let lots = inventory / cfg.order_size;
    let var_tau = cfg.sigma * cfg.sigma * cfg.horizon_secs;
    let reservation = if cfg.skew {
        mid - lots * cfg.gamma * var_tau
    } else {
        mid
    };
    let total = cfg.gamma * var_tau + (2.0 / cfg.gamma) * (1.0 + cfg.gamma / cfg.k).ln();
    // stay inside the reward band so the quotes keep scoring
    let half_spread = (total / 2.0).clamp(cfg.tick, cfg.reward.max_spread - cfg.tick / 2.0);

    let lo = cfg.tick;
    let hi = 1.0 - cfg.tick;
    // never cross the mid: bid strictly below, ask strictly above
    let floor_t = |x: f64| ((x / cfg.tick) + 1e-9).floor() * cfg.tick;
    let ceil_t = |x: f64| ((x / cfg.tick) - 1e-9).ceil() * cfg.tick;
    let mut bid = round_to_tick(
        floor_t((reservation - half_spread).min(mid - 1e-6)),
        cfg.tick,
    )
    .clamp(lo, hi);
    let mut ask = round_to_tick(
        ceil_t((reservation + half_spread).max(mid + 1e-6)),
        cfg.tick,
    )
    .clamp(lo, hi);
    if ask - bid < cfg.tick - 1e-12 {
        bid = (ask - cfg.tick).max(lo);
        ask = bid + cfg.tick;
    }
    let bid = (lots < cfg.max_inventory_lots).then_some(bid);
    let ask = (lots > -cfg.max_inventory_lots).then_some(ask);
    Quote {
        reservation,
        half_spread,
        bid,
        ask,
        size: cfg.order_size,
    }
}

/// Polymarket per-order score `S(v, s) = ((v − s)/v)² · b`, zero outside the band.
pub fn order_score(max_spread: f64, distance: f64, b: f64) -> f64 {
    if distance < 0.0 || distance > max_spread {
        return 0.0;
    }
    ((max_spread - distance) / max_spread).powi(2) * b
}

/// `Q_min` for one quote pair at `mid`.
pub fn q_min(mid: f64, q: &Quote, r: &RewardParams) -> f64 {
    let side = |px: Option<f64>| {
        px.filter(|_| q.size >= r.min_size).map_or(0.0, |p| {
            order_score(r.max_spread, (p - mid).abs(), r.b) * q.size
        })
    };
    let (q_one, q_two) = (side(q.bid), side(q.ask));
    if (0.10..=0.90).contains(&mid) {
        q_one.min(q_two).max((q_one / r.c).max(q_two / r.c))
    } else {
        q_one.min(q_two)
    }
}

// ---------------------------------------------------------------------------
// Simulator
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct SimParams {
    pub secs: usize,
    pub start_mid: f64,
    /// Fill intensity at zero distance (fills per second per side).
    pub base_intensity: f64,
    /// Reward sampling period (Polymarket samples once a minute).
    pub sample_every_secs: usize,
    pub seed: u64,
}

impl Default for SimParams {
    fn default() -> Self {
        Self {
            secs: 8 * 3_600,
            start_mid: 0.50,
            base_intensity: 0.08,
            sample_every_secs: 60,
            seed: 11,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SimReport {
    pub fills: usize,
    pub volume: f64,
    /// Spread capture + inventory mark-to-market at the final mid.
    pub trading_pnl: f64,
    pub final_inventory: f64,
    pub max_abs_inventory: f64,
    /// Standard deviation of inventory over time (shares).
    pub inventory_sd: f64,
    /// Average `Q_min` per reward sample.
    pub avg_q_min: f64,
    /// Fraction of samples in which the quotes scored (`Q_min > 0`).
    pub scoring_uptime: f64,
}

/// Simulate a maker quoting a random-walk mid with Poisson fills.
///
/// Fills arrive on each side with probability `A·e^(−k·distance)` per second
/// (the standard A–S assumption). Adverse selection is **not** modelled; see
/// the README for why that matters in practice.
pub fn simulate(cfg: &Config, p: &SimParams) -> SimReport {
    let mut rng = Rng::new(p.seed);
    let mut mid = p.start_mid;
    let (mut cash, mut inv) = (0.0f64, 0.0f64);
    let mut rep = SimReport::default();
    let (mut sum, mut sum_sq) = (0.0, 0.0);
    let (mut q_sum, mut samples, mut scoring) = (0.0, 0usize, 0usize);

    for t in 0..p.secs {
        let q = quote(mid, inv, cfg);
        if let Some(b) = q.bid {
            if rng.uniform() < p.base_intensity * (-cfg.k * (mid - b).max(0.0)).exp() {
                inv += q.size;
                cash -= q.size * b;
                rep.fills += 1;
                rep.volume += q.size;
            }
        }
        if let Some(a) = q.ask {
            if rng.uniform() < p.base_intensity * (-cfg.k * (a - mid).max(0.0)).exp() {
                inv -= q.size;
                cash += q.size * a;
                rep.fills += 1;
                rep.volume += q.size;
            }
        }
        if t % p.sample_every_secs == 0 {
            let s = q_min(mid, &q, &cfg.reward);
            q_sum += s;
            samples += 1;
            if s > 0.0 {
                scoring += 1;
            }
        }
        rep.max_abs_inventory = rep.max_abs_inventory.max(inv.abs());
        sum += inv;
        sum_sq += inv * inv;
        mid = (mid + cfg.sigma * rng.normal()).clamp(0.02, 0.98);
    }
    let n = p.secs as f64;
    rep.final_inventory = inv;
    rep.inventory_sd = (sum_sq / n - (sum / n).powi(2)).max(0.0).sqrt();
    rep.trading_pnl = cash + inv * mid;
    rep.avg_q_min = if samples > 0 {
        q_sum / samples as f64
    } else {
        0.0
    };
    rep.scoring_uptime = if samples > 0 {
        scoring as f64 / samples as f64
    } else {
        0.0
    };
    rep
}
