//! # Strategy 4: Fair-value / latency trading on short-dated crypto up/down markets
//!
//! Polymarket lists 5- and 15-minute "Will BTC be **up** at hh:mm?" markets. Their
//! payoff is a cash-or-nothing digital option on spot, so the fair price of UP
//! is the probability that spot finishes above the opening (reference) price:
//!
//! `P(up) = Φ(d₂)`, `d₂ = (ln(S/K) − ½σ²τ) / (σ√τ)`
//!
//! Spot moves on Binance / Coinbase **before** Polymarket quotes catch up. A bot
//! that reprices from the fast feed sees `fair − ask` open up for a few hundred
//! milliseconds to a few seconds after each move and lifts the stale offer.
//!
//! Polymarket added taker fees to these markets in early 2026, widely reported
//! as a response to this latency flow. The fee docs currently list `feeRate`
//! 0.05 here (up to 1.25 ¢ per share at p = 0.5), so the edge must now clear
//! `fee + buffer`. The simulator below shows exactly how lag, fee and
//! threshold interact.

use crate::book::OrderBook;
use crate::fees::FeeModel;
use crate::math::{kelly_binary, prob_above, Rng};

/// Live snapshot of one up/down market.
#[derive(Clone, Debug)]
pub struct Snapshot {
    /// Reference price captured at market open.
    pub strike: f64,
    /// Latest spot from the fast feed.
    pub spot: f64,
    /// Seconds until resolution.
    pub secs_left: f64,
    pub up: OrderBook,
    pub down: OrderBook,
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// Annualised volatility used for the fair-value model.
    pub sigma: f64,
    /// Minimum edge per share **after fees** before trading.
    pub min_edge: f64,
    /// Fraction of full Kelly to bet (0.25 = quarter Kelly).
    pub kelly_fraction: f64,
    /// Bankroll in USDC used for Kelly sizing.
    pub bankroll: f64,
    pub fee: FeeModel,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            sigma: 0.45,
            min_edge: 0.02,
            kelly_fraction: 0.25,
            bankroll: 5_000.0,
            fee: FeeModel::POLY_HIGH,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Up,
    Down,
}

#[derive(Clone, Debug)]
pub struct Order {
    pub side: Side,
    pub shares: f64,
    pub avg_price: f64,
    pub fees: f64,
    /// Model fair value of the bought side.
    pub fair: f64,
    /// Expected profit in USDC: `shares × fair − cost − fees`.
    pub expected_pnl: f64,
}

#[derive(Clone, Debug)]
pub struct Decision {
    pub fair_up: f64,
    /// `fair − best ask − fee` for UP / DOWN (per share).
    pub edge_up: f64,
    pub edge_down: f64,
    pub order: Option<Order>,
}

/// Price the market and decide whether to trade.
pub fn evaluate(s: &Snapshot, cfg: &Config) -> Decision {
    let fair_up = prob_above(s.spot, s.strike, cfg.sigma, s.secs_left);
    let edge = |fair: f64, book: &OrderBook| {
        book.best_ask()
            .map_or(f64::NEG_INFINITY, |a| fair - a - cfg.fee.per_share(a))
    };
    let edge_up = edge(fair_up, &s.up);
    let edge_down = edge(1.0 - fair_up, &s.down);

    let (side, fair, book, best) = if edge_up >= edge_down {
        (Side::Up, fair_up, &s.up, edge_up)
    } else {
        (Side::Down, 1.0 - fair_up, &s.down, edge_down)
    };
    let order = (best >= cfg.min_edge)
        .then(|| size_order(side, fair, book, cfg))
        .flatten();
    Decision {
        fair_up,
        edge_up,
        edge_down,
        order,
    }
}

/// Fractional-Kelly target, capped by the depth that still clears `min_edge`.
fn size_order(side: Side, fair: f64, book: &OrderBook, cfg: &Config) -> Option<Order> {
    let best = book.best_ask()?;
    let target_usdc = cfg.bankroll * cfg.kelly_fraction * kelly_binary(fair, best);
    let mut shares = 0.0;
    let mut budget = target_usdc;
    for l in &book.asks {
        if fair - l.price - cfg.fee.per_share(l.price) < cfg.min_edge || budget <= 0.0 {
            break;
        }
        let take = l.size.min(budget / l.price);
        shares += take;
        budget -= take * l.price;
    }
    if shares < 1.0 {
        return None;
    }
    let fill = book.buy(shares)?;
    let fees = cfg.fee.fill_fee(&fill);
    Some(Order {
        side,
        shares,
        avg_price: fill.avg_price(),
        fees,
        fair,
        expected_pnl: shares * fair - fill.notional - fees,
    })
}

// ---------------------------------------------------------------------------
// Monte-Carlo latency simulator
// ---------------------------------------------------------------------------

/// Parameters of the synthetic latency experiment.
#[derive(Clone, Copy, Debug)]
pub struct SimParams {
    /// Number of independent 15-minute rounds.
    pub rounds: usize,
    /// Round length in seconds (900 = 15 min).
    pub round_secs: usize,
    /// True annualised volatility of the simulated spot.
    pub sigma: f64,
    /// How many seconds the Polymarket quote lags the fast feed.
    pub lag_secs: usize,
    /// Half-spread the (slow) quoting side adds around its stale fair value.
    pub half_spread: f64,
    /// Shares available at the best ask each second.
    pub depth: f64,
    /// Minimum post-fee edge the bot requires.
    pub min_edge: f64,
    /// Bot does not re-enter within this many seconds of its last fill.
    pub cooldown_secs: usize,
    pub fee: FeeModel,
    pub seed: u64,
}

impl Default for SimParams {
    fn default() -> Self {
        Self {
            rounds: 400,
            round_secs: 900,
            sigma: 0.45,
            lag_secs: 3,
            half_spread: 0.01,
            depth: 50.0,
            min_edge: 0.02,
            cooldown_secs: 10,
            fee: FeeModel::POLY_HIGH,
            seed: 7,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SimReport {
    pub rounds: usize,
    pub trades: usize,
    pub shares: f64,
    pub cost: f64,
    pub fees: f64,
    pub payout: f64,
    pub pnl: f64,
    /// Fraction of trades whose side finished in the money.
    pub hit_rate: f64,
}

impl SimReport {
    pub fn pnl_per_trade(&self) -> f64 {
        if self.trades > 0 {
            self.pnl / self.trades as f64
        } else {
            0.0
        }
    }

    pub fn roi(&self) -> f64 {
        let c = self.cost + self.fees;
        if c > 0.0 {
            self.pnl / c
        } else {
            0.0
        }
    }
}

/// Simulate `rounds` up/down markets where the venue quotes off a `lag_secs`-stale
/// spot and the bot trades off the live spot. Deterministic for a given seed.
pub fn simulate(p: &SimParams) -> SimReport {
    let mut rng = Rng::new(p.seed);
    let dt = 1.0 / crate::math::SECONDS_PER_YEAR;
    let step_sd = p.sigma * dt.sqrt();
    let tick = 0.01;
    let ceil_tick = |x: f64| ((x / tick) - 1e-9).ceil() * tick;

    let mut rep = SimReport {
        rounds: p.rounds,
        ..Default::default()
    };
    let mut wins = 0usize;

    for _ in 0..p.rounds {
        let strike = 100_000.0;
        let mut path = Vec::with_capacity(p.round_secs + 1);
        path.push(strike);
        for _ in 0..p.round_secs {
            let last = *path.last().unwrap();
            path.push(last * (step_sd * rng.normal() - 0.5 * step_sd * step_sd).exp());
        }
        let settle_up = path[p.round_secs] > strike;

        // (side_is_up, shares, cost) for trades in this round
        let mut fills: Vec<(bool, f64, f64)> = Vec::new();
        let mut last_trade: Option<usize> = None;
        for t in 0..p.round_secs {
            if last_trade.is_some_and(|lt| t < lt + p.cooldown_secs) {
                continue;
            }
            let secs_left = (p.round_secs - t) as f64;
            let stale = path[t.saturating_sub(p.lag_secs)];
            let venue_fair = prob_above(stale, strike, p.sigma, secs_left);
            let up_ask = ceil_tick(venue_fair + p.half_spread).clamp(0.01, 0.99);
            let down_ask = ceil_tick(1.0 - venue_fair + p.half_spread).clamp(0.01, 0.99);

            let fair = prob_above(path[t], strike, p.sigma, secs_left);
            let e_up = fair - up_ask - p.fee.per_share(up_ask);
            let e_dn = (1.0 - fair) - down_ask - p.fee.per_share(down_ask);
            let (is_up, ask, e) = if e_up >= e_dn {
                (true, up_ask, e_up)
            } else {
                (false, down_ask, e_dn)
            };
            if e >= p.min_edge {
                fills.push((is_up, p.depth, ask * p.depth));
                rep.fees += p.fee.fee(p.depth, ask);
                last_trade = Some(t);
            }
        }
        for (is_up, shares, cost) in fills {
            rep.trades += 1;
            rep.shares += shares;
            rep.cost += cost;
            if is_up == settle_up {
                rep.payout += shares;
                wins += 1;
            }
        }
    }
    rep.pnl = rep.payout - rep.cost - rep.fees;
    rep.hit_rate = if rep.trades > 0 {
        wins as f64 / rep.trades as f64
    } else {
        0.0
    };
    rep
}
