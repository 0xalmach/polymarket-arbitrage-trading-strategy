//! # Strategy 1: Binary Dutch-book (complete-set) arbitrage
//!
//! A binary market pays exactly **1 USDC** to whichever of YES / NO wins, so a
//! YES + NO pair is a risk-free bond worth 1 at resolution (or immediately, via
//! the CTF `mergePositions` call).
//!
//! * **Buy side** – if `ask_yes + ask_no + fees < 1`, buy both and merge/redeem.
//! * **Mint side** – if `bid_yes + bid_no − fees > 1`, split 1 USDC into YES + NO
//!   and sell both.
//!
//! The academic study *"Unravelling the Probabilistic Forest"* (arXiv:2508.03474)
//! calls this *market-rebalancing arbitrage* and attributes the largest share of
//! the ~$40M of realised Polymarket arbitrage profit (Apr-2024 → Apr-2025) to it.

use crate::basket::{buy_basket, mint_and_sell, BasketConfig, BasketTrade, Leg};
use crate::book::OrderBook;
use crate::fees::FeeModel;

/// Which way the book is mispriced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// `ask_yes + ask_no < 1`: buy both, merge for 1 USDC.
    BuyBoth,
    /// `bid_yes + bid_no > 1`: split 1 USDC, sell both.
    MintAndSell,
}

#[derive(Clone, Debug)]
pub struct Opportunity {
    pub direction: Direction,
    pub trade: BasketTrade,
}

/// Top-of-book diagnostics, useful for dashboards and logging.
#[derive(Clone, Copy, Debug)]
pub struct Diagnostics {
    /// `ask_yes + ask_no` (below 1 ⇒ buy-side edge).
    pub ask_sum: Option<f64>,
    /// `bid_yes + bid_no` (above 1 ⇒ mint-side edge).
    pub bid_sum: Option<f64>,
}

pub fn diagnostics(yes: &OrderBook, no: &OrderBook) -> Diagnostics {
    Diagnostics {
        ask_sum: yes.best_ask().zip(no.best_ask()).map(|(a, b)| a + b),
        bid_sum: yes.best_bid().zip(no.best_bid()).map(|(a, b)| a + b),
    }
}

/// Scan both directions and return the more profitable opportunity, if any.
pub fn scan(
    yes: &OrderBook,
    no: &OrderBook,
    fee: FeeModel,
    cfg: BasketConfig,
) -> Option<Opportunity> {
    let legs = [Leg::new("YES", yes, fee), Leg::new("NO", no, fee)];
    let buy = buy_basket(&legs, 1.0, cfg).map(|trade| Opportunity {
        direction: Direction::BuyBoth,
        trade,
    });
    let mint = mint_and_sell(&legs, 1.0, cfg).map(|trade| Opportunity {
        direction: Direction::MintAndSell,
        trade,
    });
    match (buy, mint) {
        (Some(a), Some(b)) => Some(if a.trade.profit >= b.trade.profit {
            a
        } else {
            b
        }),
        (a, b) => a.or(b),
    }
}
