//! Human-readable demo runs for each strategy. Used by `cargo run`, the
//! `examples/` binaries and the integration tests (which assert on the output),
//! so the logs in the README are always reproducible.

use std::fmt::Write;

use crate::basket::{BasketConfig, BasketTrade};
use crate::fees::FeeModel;
use crate::report::{pct, pnl, usd, Table};
use crate::scenarios;
use crate::strategies::{cross_venue, dutch_book, fair_value, market_maker, negrisk};

fn header(out: &mut String, n: u8, title: &str) {
    let bar = "=".repeat(72);
    let _ = writeln!(out, "{bar}\n STRATEGY {n} | {title}\n{bar}");
}

fn trade_table(t: &BasketTrade) -> String {
    let mut tab = Table::new(["leg", "shares", "avg px", "worst px", "notional", "fee"]);
    for l in &t.legs {
        tab.row([
            l.label.clone(),
            format!("{:.0}", l.fill.shares),
            format!("{:.4}", l.fill.avg_price()),
            format!("{:.2}", l.fill.worst_price().unwrap_or(0.0)),
            usd(l.fill.notional),
            usd(l.fee),
        ]);
    }
    tab.render()
}

fn trade_summary(out: &mut String, t: &BasketTrade) {
    let _ = writeln!(
        out,
        "sets {:.0} | cost {} | fees {} | payout {} | profit {} ({} / set) | ROI {}",
        t.sets,
        usd(t.cost),
        usd(t.fees),
        usd(t.payout),
        pnl(t.profit),
        usd(t.profit_per_set()),
        pct(t.roi())
    );
}

/// Strategy 1 – binary Dutch book.
pub fn dutch_book() -> String {
    let mut out = String::new();
    header(&mut out, 1, "Binary Dutch-book (complete-set) arbitrage");
    let cfg = BasketConfig {
        max_sets: 5_000.0,
        min_profit_per_set: 0.01,
    };
    let fee = FeeModel::POLY_LOW;

    let cases = [
        ("A: asks too cheap", scenarios::dutch_book()),
        ("B: bids too rich", scenarios::dutch_book_mint()),
        ("C: efficient book", scenarios::dutch_book_efficient()),
    ];
    for (name, (yes, no)) in cases {
        let d = dutch_book::diagnostics(&yes, &no);
        let _ = writeln!(
            out,
            "\n[{name}] ask_yes+ask_no = {:.2} | bid_yes+bid_no = {:.2} | feeRate 0.01, buffer 0.01/set",
            d.ask_sum.unwrap_or(f64::NAN),
            d.bid_sum.unwrap_or(f64::NAN)
        );
        match dutch_book::scan(&yes, &no, fee, cfg) {
            Some(o) => {
                let _ = writeln!(out, "-> {:?}", o.direction);
                out.push_str(&trade_table(&o.trade));
                trade_summary(&mut out, &o.trade);
            }
            None => {
                let _ = writeln!(out, "-> no trade: no level clears fees + buffer");
            }
        }
    }
    out
}

/// Strategy 2 – NegRisk rebalancing.
pub fn negrisk() -> String {
    let mut out = String::new();
    header(&mut out, 2, "NegRisk multi-outcome rebalancing");
    let event = scenarios::negrisk_event();
    let d = negrisk::diagnostics(&event).expect("books have asks");
    let _ = writeln!(
        out,
        "{} outcomes | sum(YES asks) = {:.2} (fair 1.00) | sum(NO asks) = {:.2} (fair {:.2}) | feeRate 0.05",
        d.outcomes,
        d.yes_ask_sum,
        d.no_ask_sum,
        d.outcomes as f64 - 1.0
    );
    let cfg = BasketConfig {
        max_sets: 5_000.0,
        min_profit_per_set: 0.01,
    };
    match negrisk::scan(&event, FeeModel::POLY_HIGH, cfg) {
        Some(o) => {
            let _ = writeln!(out, "-> buy basket {:?}", o.basket);
            out.push_str(&trade_table(&o.trade));
            trade_summary(&mut out, &o.trade);
        }
        None => {
            let _ = writeln!(out, "-> no trade");
        }
    }
    out
}

/// Strategy 3 – Polymarket ⇄ Kalshi.
pub fn cross_venue() -> String {
    let mut out = String::new();
    header(&mut out, 3, "Cross-venue arbitrage (Polymarket <-> Kalshi)");
    let (poly, kalshi) = scenarios::cross_venue();
    let mut tab = Table::new([
        "venue",
        "YES bid",
        "YES ask",
        "NO bid",
        "NO ask",
        "fee model",
    ]);
    for v in [&poly, &kalshi] {
        let f = |x: Option<f64>| x.map_or("-".into(), |p| format!("{p:.2}"));
        tab.row([
            v.name.clone(),
            f(v.yes.best_bid()),
            f(v.yes.best_ask()),
            f(v.no.best_bid()),
            f(v.no.best_ask()),
            format!("{:?}", v.fee),
        ]);
    }
    out.push_str(&tab.render());
    let cfg = cross_venue::Config {
        basket: BasketConfig {
            max_sets: 5_000.0,
            min_profit_per_set: 0.005,
        },
        resolution_buffer: 0.01,
    };
    let _ = writeln!(
        out,
        "buffer: 0.005 execution + 0.010 resolution-risk per set"
    );
    match cross_venue::scan(&poly, &kalshi, cfg) {
        Some(o) => {
            let _ = writeln!(out, "-> YES on {} + NO on {}", o.yes_venue, o.no_venue);
            out.push_str(&trade_table(&o.trade));
            trade_summary(&mut out, &o.trade);
        }
        None => {
            let _ = writeln!(out, "-> no trade");
        }
    }
    out
}

/// Strategy 4 – fair-value snapshot plus latency Monte-Carlo.
pub fn fair_value() -> String {
    let mut out = String::new();
    header(&mut out, 4, "Fair-value / latency on 15-min crypto up/down");
    let snap = scenarios::up_down();
    let cfg = fair_value::Config::default();
    let d = fair_value::evaluate(&snap, &cfg);
    let _ = writeln!(
        out,
        "spot {:.0} vs strike {:.0} ({:+.2}%), {}s left, sigma {:.0}%",
        snap.spot,
        snap.strike,
        (snap.spot / snap.strike - 1.0) * 100.0,
        snap.secs_left,
        cfg.sigma * 100.0
    );
    let _ = writeln!(
        out,
        "fair P(up) = {:.4} | best ask UP {:.2} DOWN {:.2} | edge after fee: UP {:+.4} DOWN {:+.4}",
        d.fair_up,
        snap.up.best_ask().unwrap_or(f64::NAN),
        snap.down.best_ask().unwrap_or(f64::NAN),
        d.edge_up,
        d.edge_down
    );
    match &d.order {
        Some(o) => {
            let _ = writeln!(
                out,
                "-> BUY {:?} {:.0} sh @ avg {:.4} | fees {} | fair {:.4} | expected PnL {}",
                o.side,
                o.shares,
                o.avg_price,
                usd(o.fees),
                o.fair,
                pnl(o.expected_pnl)
            );
        }
        None => {
            let _ = writeln!(out, "-> no trade");
        }
    }

    let _ = writeln!(
        out,
        "\nMonte-Carlo: 400 rounds x 900s, venue quotes off a stale spot, 50 sh per fill"
    );
    let mut tab = Table::new([
        "lag",
        "feeRate",
        "trades",
        "hit rate",
        "cost",
        "fees",
        "PnL",
        "PnL/trade",
        "ROI",
    ]);
    let runs: [(usize, FeeModel); 6] = [
        (0, FeeModel::POLY_HIGH),
        (1, FeeModel::POLY_HIGH),
        (3, FeeModel::POLY_HIGH),
        (5, FeeModel::POLY_HIGH),
        (3, FeeModel::Zero),
        (3, FeeModel::Polymarket { rate: 0.10 }),
    ];
    for (lag, fee) in runs {
        let r = fair_value::simulate(&fair_value::SimParams {
            lag_secs: lag,
            fee,
            ..Default::default()
        });
        let rate = match fee {
            FeeModel::Polymarket { rate } => format!("{rate:.2}"),
            _ => "0.00".into(),
        };
        tab.row([
            format!("{lag}s"),
            rate,
            r.trades.to_string(),
            pct(r.hit_rate),
            usd(r.cost),
            usd(r.fees),
            pnl(r.pnl),
            pnl(r.pnl_per_trade()),
            pct(r.roi()),
        ]);
    }
    out.push_str(&tab.render());
    out
}

/// Strategy 5 – reward-aware market making.
pub fn market_maker() -> String {
    let mut out = String::new();
    header(
        &mut out,
        5,
        "Reward-aware market making (Avellaneda-Stoikov)",
    );
    let cfg = market_maker::Config::default();
    let _ = writeln!(
        out,
        "gamma {} | sigma {}/sqrt(s) | k {} | tau {}s | lot {} sh | reward band +/-{:.2}, min {} sh",
        cfg.gamma, cfg.sigma, cfg.k, cfg.horizon_secs, cfg.order_size, cfg.reward.max_spread, cfg.reward.min_size
    );
    let mid = 0.50;
    let mut tab = Table::new(["inventory", "reservation", "bid", "ask", "Q_min"]);
    for lots in [-6.0, -3.0, 0.0, 3.0, 6.0, 10.0] {
        let q = market_maker::quote(mid, lots * cfg.order_size, &cfg);
        let f = |x: Option<f64>| x.map_or("pulled".into(), |p| format!("{p:.2}"));
        tab.row([
            format!("{:+.0} sh", lots * cfg.order_size),
            format!("{:.4}", q.reservation),
            f(q.bid),
            f(q.ask),
            format!("{:.1}", market_maker::q_min(mid, &q, &cfg.reward)),
        ]);
    }
    let _ = writeln!(out, "Quotes at mid {mid:.2}:");
    out.push_str(&tab.render());

    let p = market_maker::SimParams::default();
    let _ = writeln!(
        out,
        "\nSimulation: {}h random-walk mid, Poisson fills, seed {}",
        p.secs / 3600,
        p.seed
    );
    let mut tab = Table::new([
        "quoting",
        "fills",
        "volume",
        "trading PnL",
        "final inv",
        "max |inv|",
        "inv sd",
        "avg Q_min",
        "scoring",
    ]);
    for (name, skew) in [("naive symmetric", false), ("A-S skewed", true)] {
        let c = market_maker::Config { skew, ..cfg };
        let r = market_maker::simulate(&c, &p);
        tab.row([
            name.to_string(),
            r.fills.to_string(),
            format!("{:.0}", r.volume),
            pnl(r.trading_pnl),
            format!("{:+.0}", r.final_inventory),
            format!("{:.0}", r.max_abs_inventory),
            format!("{:.0}", r.inventory_sd),
            format!("{:.1}", r.avg_q_min),
            pct(r.scoring_uptime),
        ]);
    }
    out.push_str(&tab.render());
    out
}

/// All five demos, in order.
pub fn all() -> String {
    [
        dutch_book(),
        negrisk(),
        cross_venue(),
        fair_value(),
        market_maker(),
    ]
    .join("\n")
}
