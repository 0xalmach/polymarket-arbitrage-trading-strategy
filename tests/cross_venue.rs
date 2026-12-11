use pm_strategies::strategies::cross_venue::{self, Config};
use pm_strategies::{scenarios, BasketConfig};

fn cfg(resolution_buffer: f64) -> Config {
    Config {
        basket: BasketConfig {
            max_sets: 5_000.0,
            min_profit_per_set: 0.005,
        },
        resolution_buffer,
    }
}

#[test]
fn finds_yes_on_polymarket_no_on_kalshi() {
    let (poly, kalshi) = scenarios::cross_venue();
    let o = cross_venue::scan(&poly, &kalshi, cfg(0.01)).unwrap();
    assert_eq!(o.yes_venue, "Polymarket");
    assert_eq!(o.no_venue, "Kalshi");
    assert_eq!(o.trade.sets, 400.0);
    // Kalshi leg: ceil_cent(0.07 * 400 * 0.53 * 0.47) = 6.98
    assert!((o.trade.legs[1].fee - 6.98).abs() < 1e-9);
}

#[test]
fn argument_order_does_not_matter() {
    let (poly, kalshi) = scenarios::cross_venue();
    let a = cross_venue::scan(&poly, &kalshi, cfg(0.01)).unwrap();
    let b = cross_venue::scan(&kalshi, &poly, cfg(0.01)).unwrap();
    assert_eq!(a.yes_venue, b.yes_venue);
    assert!((a.trade.profit - b.trade.profit).abs() < 1e-9);
}

#[test]
fn large_resolution_buffer_blocks_the_trade() {
    let (poly, kalshi) = scenarios::cross_venue();
    assert!(cross_venue::scan(&poly, &kalshi, cfg(0.05)).is_none());
}

#[test]
fn bigger_buffer_means_fewer_sets() {
    let (poly, kalshi) = scenarios::cross_venue();
    let loose = cross_venue::scan(&poly, &kalshi, cfg(0.0)).unwrap();
    let tight = cross_venue::scan(&poly, &kalshi, cfg(0.02)).unwrap();
    assert!(tight.trade.sets <= loose.trade.sets);
    assert!(tight.trade.profit_per_set() >= loose.trade.profit_per_set() - 1e-12);
}
