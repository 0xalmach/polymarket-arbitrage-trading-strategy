<div align="center">

<a href="assets/demo.mp4">
  <img src="assets/demo-preview.gif" alt="Polymarket trading bot running on BTC 15-minute up/down markets" width="100%">
</a>

<sub>▶ <a href="assets/demo.mp4"><b>Watch the full demo video (3:43)</b></a> &nbsp;·&nbsp; a bot setup on Polymarket's BTC 15-minute up/down markets</sub>

# Polymarket Arbitrage & Trading Strategies

**Five competitive Polymarket strategies, explained step by step and implemented in dependency-free Rust, with tests you can run.**

[![CI](https://github.com/0xalmach/polymarket-arbitrage-trading-strategy/actions/workflows/ci.yml/badge.svg)](https://github.com/0xalmach/polymarket-arbitrage-trading-strategy/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/rust-stable-orange?logo=rust)
![Tests](https://img.shields.io/badge/tests-51%20passing-brightgreen)
![Dependencies](https://img.shields.io/badge/dependencies-0-blue)
[![License: MIT](https://img.shields.io/badge/license-MIT-yellow.svg)](LICENSE)
[![Telegram](https://img.shields.io/badge/Telegram-@almachquant-26A5E4?logo=telegram&logoColor=white)](https://t.me/almachquant)

[Quick start](#-quick-start) ·
[Strategies](#-the-five-strategies-at-a-glance) ·
[Fees](#-fees-the-number-that-decides-everything) ·
[Tests](#-test-suite) ·
[Going live](#-from-research-to-production) ·
[Sources](#-research--sources)

</div>

> [!WARNING]
> This is a **research and education** repository. The order books in the demos are **synthetic** and the simulations leave out competition, adverse selection and outages. Nothing here is financial advice or a promise of profit. Read the platform's Terms of Service and check that prediction markets are legal where you live before trading real money.

---

## 💡 Why this repo exists

Polymarket is an on-chain central limit order book (CLOB) in which every outcome is a token that pays **$1** if it resolves YES and **$0** otherwise. Because payouts are this simple, prices are tied together by strict rules (*YES + NO = 1*, *Σ outcomes = 1*, *same event = same price*). Whenever the order book drifts away from those rules, a bot can lock in the difference.

An academic study of on-chain data (*Unravelling the Probabilistic Forest: Arbitrage in Prediction Markets*, arXiv:2508.03474) estimates that about **$40M** of arbitrage profit was realised on Polymarket between April 2024 and April 2025. Most of that edge is now competed for by bots in milliseconds. To compete, you need to:

1. know **exactly** which mispricing you're targeting,
2. cost it **correctly**, including fees, depth and slippage, and
3. know **when not to trade**.

This repo covers all three, one strategy at a time.

## 🧭 The five strategies at a glance

| # | Strategy | Edge comes from | Risk profile | Speed needed | Typical edge / share |
|:-:|---|---|---|:-:|:-:|
| 1 | [**Binary Dutch book**](#1-binary-dutch-book-complete-set-arbitrage) | `YES + NO ≠ $1` in one market | ✅ Risk-free once both legs fill | ⚡⚡⚡ | 0.5–3 ¢ |
| 2 | [**NegRisk rebalancing**](#2-negrisk-multi-outcome-rebalancing) | `Σ YES ≠ $1` across N outcomes | ✅ Risk-free once all legs fill | ⚡⚡ | 1–5 ¢ |
| 3 | [**Cross-venue arbitrage**](#3-cross-venue-arbitrage-polymarket--kalshi) | Same event priced differently on Polymarket vs Kalshi | ⚠️ Resolution-rule mismatch | ⚡⚡ | 1–5 ¢ |
| 4 | [**Fair-value / latency**](#4-fair-value--latency-trading-on-15-min-crypto-markets) | Stale quotes after a spot move on Binance | 🎲 Statistical (+EV, not risk-free) | ⚡⚡⚡⚡ | 2–8 ¢ |
| 5 | [**Reward-aware market making**](#5-reward-aware-market-making) | Spread + daily liquidity rewards, with zero maker fees | 📦 Inventory / adverse selection | ⚡ | spread + rewards |

```mermaid
flowchart LR
    subgraph DATA["📡 Market data"]
        PM[Polymarket CLOB<br/>books · trades]
        KX[Kalshi books]
        BN[Binance / Coinbase<br/>spot feed]
    end
    subgraph CORE["🦀 pm_strategies (this crate)"]
        BOOK[OrderBook<br/>sweep · VWAP]
        FEES[FeeModel<br/>Polymarket · Kalshi]
        BASKET[Basket engine<br/>greedy level walk]
        S1[1 · Dutch book]
        S2[2 · NegRisk]
        S3[3 · Cross-venue]
        S4[4 · Fair value]
        S5[5 · Market maker]
    end
    EXEC["🚀 Your execution layer<br/>(signing, order routing, risk)"]

    PM --> BOOK
    KX --> BOOK
    BN --> S4
    BOOK --> BASKET
    FEES --> BASKET
    BASKET --> S1 & S2 & S3
    BOOK --> S4 & S5
    FEES --> S4
    S1 & S2 & S3 & S4 & S5 -->|fully-costed trade plan| EXEC
```

Each strategy is a **pure function**: it takes order books and prices and returns a trade plan with every cost included. The crate does no network I/O and never touches private keys, so every result in this README can be reproduced exactly on your own machine.

---

## 🚀 Quick start

```bash
git clone https://github.com/0xalmach/polymarket-arbitrage-trading-strategy
cd polymarket-arbitrage-trading-strategy

cargo run                      # all five strategy reports
cargo run -- 3                 # just one (1-5, or: dutch-book | negrisk | cross-venue | fair-value | market-maker)
cargo run --example negrisk    # same reports as standalone examples
cargo test                     # 51 unit + integration tests
```

You only need a stable Rust toolchain ([rustup.rs](https://rustup.rs)). The crate has **no dependencies**: the normal CDF, RNG and order-book math are all written in-crate.

---

## 💸 Fees: the number that decides everything

Every strategy below is a thin edge, and **taker fees are the biggest cost**. Both venues charge a fee shaped like *p(1−p)*: it peaks at 50 ¢ and shrinks to almost nothing near 0 ¢ and 100 ¢.

**Polymarket** ([docs](https://docs.polymarket.com/trading/fees.md)). Makers pay nothing.

```math
\text{fee}_{\text{PM}} = C \cdot \text{feeRate} \cdot p\,(1-p)
```

| Category | feeRate | Fee per share at 50 ¢ |
|---|:-:|:-:|
| BTC 5 / 15-min up/down, sports, elections, finance | 0.05 | 1.25 ¢ |
| Most other crypto, economics, culture, weather… | 0.01 | 0.25 ¢ |
| Geopolitics | 0 | 0 |

**Kalshi** (standard taker schedule, rounded **up** to the cent per order):

```math
\text{fee}_{\text{K}} = \left\lceil 0.07 \cdot C \cdot P\,(1-P) \right\rceil_{\text{cent}}
```

Both are implemented in [`src/fees.rs`](src/fees.rs) and unit-tested against the values in Polymarket's published fee table.

> [!TIP]
> Since the fee scales with *p(1−p)*, a 3-cent mispricing in a **50/50** market can be completely wiped out by fees, while the same mispricing in a **92/8** market is almost fee-free. Always compare edges *after* fees.

---

## 1. Binary Dutch book (complete-set arbitrage)

**Idea.** A YES share and a NO share of the same market always pay exactly $1 between them. If you can buy both for less than $1 (after fees), you lock in the difference. Polymarket's Conditional Token Framework (CTF) also works the other way: you can **split** $1 into YES + NO at any time, and **merge** YES + NO back into $1.

```mermaid
flowchart TD
    A[Read YES & NO books] --> B{"ask_YES + ask_NO + fees < $1 − buffer?"}
    B -- yes --> C[Buy YES + NO<br/>walk both ladders together]
    C --> D[mergePositions → $1 per set<br/>or hold to resolution]
    B -- no --> E{"bid_YES + bid_NO − fees > $1 + buffer?"}
    E -- yes --> F[splitPosition: $1 → YES + NO]
    F --> G[Sell YES + NO into the bids]
    E -- no --> H[No trade ✋]
```

**Math.** The *marginal* set is worth taking while

```math
\underbrace{a_{\text{YES}} + a_{\text{NO}}}_{\text{asks at current level}} + f(a_{\text{YES}}) + f(a_{\text{NO}}) \;\le\; 1 - \beta
```

and for the mint side

```math
b_{\text{YES}} + b_{\text{NO}} - f(b_{\text{YES}}) - f(b_{\text{NO}}) \;\ge\; 1 + \beta
```

where *f(p)* is the per-share fee and *β* is a safety buffer that covers latency and partial-fill risk. Profit on the whole fill:

```math
\Pi = S \cdot 1 \;-\; \sum_{\text{legs}}\sum_{\text{levels}} p_\ell\,q_\ell \;-\; \text{fees}
```

**How the engine sizes it** ([`src/basket.rs`](src/basket.rs)): it walks both ask ladders *level by level*, at each step taking the largest quantity **both** legs can fill. It stops as soon as the next set would no longer clear the buffer. That's why it buys 200 sets in the example below rather than the 120 at top-of-book or the 1,220 that the deeper book would allow.

**Run it:** `cargo run -- 1`

```text
========================================================================
 STRATEGY 1 | Binary Dutch-book (complete-set) arbitrage
========================================================================

[A: asks too cheap] ask_yes+ask_no = 0.97 | bid_yes+bid_no = 0.93 | feeRate 0.01, buffer 0.01/set
-> BuyBoth
+-----+--------+--------+----------+----------+-------+
| leg | shares | avg px | worst px | notional |   fee |
+-----+--------+--------+----------+----------+-------+
| YES |    200 | 0.4740 |     0.48 |   $94.80 | $0.50 |
| NO  |    200 | 0.5000 |     0.50 |  $100.00 | $0.50 |
+-----+--------+--------+----------+----------+-------+
sets 200 | cost $194.80 | fees $1.00 | payout $200.00 | profit +$4.20 ($0.02 / set) | ROI 2.15%

[B: bids too rich] ask_yes+ask_no = 1.07 | bid_yes+bid_no = 1.03 | feeRate 0.01, buffer 0.01/set
-> MintAndSell
+-----+--------+--------+----------+----------+-------+
| leg | shares | avg px | worst px | notional |   fee |
+-----+--------+--------+----------+----------+-------+
| YES |    150 | 0.5800 |     0.58 |   $87.00 | $0.37 |
| NO  |    150 | 0.4467 |     0.44 |   $67.00 | $0.37 |
+-----+--------+--------+----------+----------+-------+
sets 150 | cost $150.00 | fees $0.74 | payout $154.00 | profit +$3.26 ($0.02 / set) | ROI 2.17%

[C: efficient book] ask_yes+ask_no = 1.01 | bid_yes+bid_no = 0.99 | feeRate 0.01, buffer 0.01/set
-> no trade: no level clears fees + buffer
```

**Why it's competitive.** In liquid binary markets these gaps last **seconds**, and the leading bots watch the WebSocket feed and send both legs as fill-or-kill orders. In practice the edge goes to whoever reacts fastest, and the biggest risk is **leg risk**: one leg fills, the other doesn't, and you're left holding a directional position.

---

## 2. NegRisk multi-outcome rebalancing

**Idea.** In a multi-outcome ("NegRisk") event such as *"Who wins the nomination?"*, exactly one outcome resolves YES. Buying one YES of **every** outcome therefore pays **exactly $1**, and buying one NO of every outcome pays exactly **$(n−1)**. Each outcome has its own thin order book with its own spread, so the sum drifts away from fair value much more often than in binary markets.

```mermaid
flowchart LR
    subgraph EVENT["NegRisk event · exactly one outcome wins"]
        A[YES · Candidate A<br/>ask 0.30]
        B[YES · Candidate B<br/>ask 0.23]
        C[YES · Candidate C<br/>ask 0.18]
        D[YES · Candidate D<br/>ask 0.13]
        E[YES · Field<br/>ask 0.09]
    end
    A & B & C & D & E --> S["Σ asks = 0.93<br/>+ fees 0.037"]
    S --> P["Pays exactly $1.00<br/>whichever outcome wins"]
    P --> R["Locked edge ≈ 3 ¢ / set"]
```

**Math.** With *n* mutually exclusive outcomes:

```math
\sum_{i=1}^{n} \left(a^{\text{YES}}_i + f(a^{\text{YES}}_i)\right) < 1 - \beta
\quad\Longrightarrow\quad \text{buy the YES basket, payout } 1
```

```math
\sum_{i=1}^{n} \left(a^{\text{NO}}_i + f(a^{\text{NO}}_i)\right) < (n-1) - \beta
\quad\Longrightarrow\quad \text{buy the NO basket, payout } n-1
```

The NegRisk adapter's `convertPositions` (NO tokens → YES tokens + USDC) is what keeps the NO side tied to the YES side on-chain.

**Run it:** `cargo run -- 2`

```text
========================================================================
 STRATEGY 2 | NegRisk multi-outcome rebalancing
========================================================================
5 outcomes | sum(YES asks) = 0.93 (fair 1.00) | sum(NO asks) = 4.17 (fair 4.00) | feeRate 0.05
-> buy basket AllYes
+-----------------+--------+--------+----------+----------+-------+
| leg             | shares | avg px | worst px | notional |   fee |
+-----------------+--------+--------+----------+----------+-------+
| YES Candidate A |    300 | 0.3000 |     0.30 |   $90.00 | $3.15 |
| YES Candidate B |    300 | 0.2333 |     0.25 |   $70.00 | $2.68 |
| YES Candidate C |    300 | 0.1800 |     0.18 |   $54.00 | $2.21 |
| YES Candidate D |    300 | 0.1300 |     0.13 |   $39.00 | $1.70 |
| YES Field       |    300 | 0.0900 |     0.09 |   $27.00 | $1.23 |
+-----------------+--------+--------+----------+----------+-------+
sets 300 | cost $280.00 | fees $10.97 | payout $300.00 | profit +$9.03 ($0.03 / set) | ROI 3.10%
```

Note how the 0.05 fee rate ate **over half** of the raw 7-cent overround. The same basket in a 0.01-fee category would make roughly twice the profit per set.

**Why it's competitive.** The ask sum is easy to compute, but executing **n legs at once** is hard. Partial fills are the main risk, and the profit is shared among the few bots that can submit all legs inside one block.

---

## 3. Cross-venue arbitrage (Polymarket ⇄ Kalshi)

**Idea.** The same real-world event is often listed on several venues, each with **its own order book and fee schedule**. If YES on venue A plus NO on venue B costs less than $1 after both venues' fees, you're paid $1 whatever happens, **provided both venues resolve the event the same way.**

```mermaid
sequenceDiagram
    autonumber
    participant Bot
    participant PM as Polymarket
    participant K as Kalshi
    Bot->>PM: GET book (YES / NO)
    Bot->>K: GET book (YES / NO)
    Note over Bot: try both pairings<br/>YES@PM + NO@K · YES@K + NO@PM<br/>cost + feePM + feeK < 1 − exec − resolution buffer?
    Bot->>PM: BUY YES (FOK) 400 @ ≤ 0.43
    Bot->>K: BUY NO (FOK) 400 @ ≤ 0.53
    Note over PM,K: capital locked until both settle
    PM-->>Bot: YES pays $1 (if event happens)
    K-->>Bot: NO pays $1 (if it doesn't)
```

**Math.**

```math
a^{\text{YES}}_A + a^{\text{NO}}_B + f_A\!\left(a^{\text{YES}}_A\right) + f_B\!\left(a^{\text{NO}}_B\right) \;<\; 1 - \beta_{\text{exec}} - \beta_{\text{resolution}}
```

The extra **resolution buffer** *β*<sub>resolution</sub> prices in the risk that the venues' rules disagree (different data sources, cut-off times, or "announced" vs "effective"). If they do, both legs can lose. The engine tries both pairings and returns the better one.

**Run it:** `cargo run -- 3`

```text
========================================================================
 STRATEGY 3 | Cross-venue arbitrage (Polymarket <-> Kalshi)
========================================================================
+------------+---------+---------+--------+--------+---------------------------+
| venue      | YES bid | YES ask | NO bid | NO ask |                 fee model |
+------------+---------+---------+--------+--------+---------------------------+
| Polymarket |    0.41 |    0.42 |   0.57 |   0.59 | Polymarket { rate: 0.01 } |
| Kalshi     |    0.46 |    0.47 |   0.52 |   0.53 |     Kalshi { coef: 0.07 } |
+------------+---------+---------+--------+--------+---------------------------+
buffer: 0.005 execution + 0.010 resolution-risk per set
-> YES on Polymarket + NO on Kalshi
+------------------+--------+--------+----------+----------+-------+
| leg              | shares | avg px | worst px | notional |   fee |
+------------------+--------+--------+----------+----------+-------+
| YES @ Polymarket |    400 | 0.4225 |     0.43 |  $169.00 | $0.98 |
| NO @ Kalshi      |    400 | 0.5300 |     0.53 |  $212.00 | $6.98 |
+------------------+--------+--------+----------+----------+-------+
sets 400 | cost $381.00 | fees $7.96 | payout $400.00 | profit +$11.04 ($0.03 / set) | ROI 2.84%
```

**Why it's competitive.** You need funded accounts on both venues, your capital is locked until **both** settle (so annualised returns depend heavily on time to resolution), and Kalshi's fee peaks at 1.75 ¢ per contract at 50 ¢. The real edge is in **reading the rules carefully** and only trading events whose resolution criteria truly match.

---

## 4. Fair-value / latency trading on 15-min crypto markets

**Idea.** Polymarket's 5- and 15-minute *"BTC Up or Down"* markets are **digital options** on spot. Spot moves on Binance first, and Polymarket's quotes catch up a moment later. A bot that reprices from the fast feed can buy the stale side before makers adjust. This is the market shown in the video at the top.

```mermaid
sequenceDiagram
    participant BN as Binance spot (fast)
    participant Bot
    participant PM as Polymarket book (slow)
    BN->>Bot: BTC +0.18% (t = 0 ms)
    Note over Bot: fair P(up) = Φ(d₂) = 0.926
    PM-->>Bot: best ask UP still 0.84 (stale)
    Note over Bot: edge = 0.926 − 0.84 − fee = +7.9¢ ≥ min_edge
    Bot->>PM: BUY UP, ¼-Kelly size, walk asks while edge ≥ 2¢
    Note over PM: makers requote a few seconds later (window closes)
    PM-->>Bot: settles at expiry: $1 if spot > strike
```

**Math.** Under a lognormal (GBM) model with zero drift, UP pays $1 if *S<sub>T</sub> > K*:

```math
P(\text{up}) = \Phi(d_2), \qquad d_2 = \frac{\ln(S/K) - \tfrac12\sigma^2\tau}{\sigma\sqrt{\tau}}
```

The bot buys when the post-fee edge clears a threshold *θ*:

```math
\text{edge} = P(\text{up}) - a_{\text{UP}} - \text{feeRate}\cdot a_{\text{UP}}(1 - a_{\text{UP}}) \;\ge\; \theta
```

and sizes with **fractional Kelly** for a binary contract bought at price *p* with model probability *q*:

```math
f^{*} = \frac{q - p}{1 - p}, \qquad \text{stake} = \lambda \cdot f^{*} \cdot \text{bankroll}, \quad \lambda = \tfrac14
```

**Run it:** `cargo run -- 4`

```text
========================================================================
 STRATEGY 4 | Fair-value / latency on 15-min crypto up/down
========================================================================
spot 100180 vs strike 100000 (+0.18%), 240s left, sigma 45%
fair P(up) = 0.9262 | best ask UP 0.84 DOWN 0.17 | edge after fee: UP +0.0795 DOWN -0.1033
-> BUY Up 750 sh @ avg 0.8720 | fees $4.17 | fair 0.9262 | expected PnL +$36.48

Monte-Carlo: 400 rounds x 900s, venue quotes off a stale spot, 50 sh per fill
+-----+---------+--------+----------+------------+----------+------------+-----------+-------+
| lag | feeRate | trades | hit rate |       cost |     fees |        PnL | PnL/trade |   ROI |
+-----+---------+--------+----------+------------+----------+------------+-----------+-------+
| 0s  |    0.05 |      0 |    0.00% |      $0.00 |    $0.00 |     +$0.00 |    +$0.00 | 0.00% |
| 1s  |    0.05 |   2992 |   51.97% |  $71004.00 | $1524.12 |  +$5221.88 |    +$1.75 | 7.20% |
| 3s  |    0.05 |  11239 |   52.77% | $271012.50 | $5796.46 | +$19741.04 |    +$1.76 | 7.13% |
| 5s  |    0.05 |  14948 |   52.89% | $362838.50 | $7622.32 | +$24839.18 |    +$1.66 | 6.70% |
| 3s  |    0.00 |  16471 |   52.27% | $403088.50 |    $0.00 | +$27361.50 |    +$1.66 | 6.79% |
| 3s  |    0.10 |   7083 |   53.06% | $166428.00 | $7121.24 | +$14350.76 |    +$2.03 | 8.27% |
+-----+---------+--------+----------+------------+----------+------------+-----------+-------+
```

**Reading the Monte-Carlo.** Each row is 400 synthetic 15-minute rounds. The venue quotes off a spot price that is `lag` seconds old, and the bot trades off the live spot.

* **0 s lag → 0 trades.** If quotes are up to date, the spread plus the fee always exceeds the edge. *There is nothing to arbitrage without stale quotes.*
* **The hit rate is only ~52–53 %.** This is **not** risk-free: the bot loses almost half its trades. It profits because it buys each one *below* fair value.
* **Fees act as a filter.** Raising the fee rate cuts the number of trades, but the trades that remain carry a bigger edge each.

> [!IMPORTANT]
> The simulator assumes 50 shares are always available at the stale price and that **no other bot is competing**. In reality dozens of bots race for the same stale quote, and their combined speed is what sets the real lag. Treat these numbers as an upper bound that shows how the strategy works, not as a backtest.

---

## 5. Reward-aware market making

**Idea.** Instead of taking liquidity, **provide** it. Makers on Polymarket pay **no fees**, earn the bid-ask spread, and receive **daily liquidity rewards** for resting orders near the midpoint. The edge comes in steadily over time rather than from single trades. The main risk is **inventory**: if one side keeps getting hit, you end up holding a large directional position.

```mermaid
flowchart LR
    M[mid m, inventory q] --> R["reservation price<br/>r = m − q·γ·σ²·τ"]
    R --> SPR["optimal spread<br/>δ = γσ²τ + (2/γ)·ln(1 + γ/k)"]
    SPR --> CL["snap to tick · keep inside reward band v<br/>pull side at inventory cap"]
    CL --> POST[post bid / ask]
    POST --> FILL{fills?}
    FILL -- bid hit --> INV1[q += lot]
    FILL -- ask lifted --> INV2[q −= lot]
    INV1 & INV2 --> M
    POST --> SCORE["reward score every minute<br/>Q_min"]
```

**Quoting math** (Avellaneda & Stoikov, 2008, adapted to a [0, 1] price range):

```math
r = m - q\,\gamma\,\sigma^2\tau, \qquad
\delta = \gamma\sigma^2\tau + \frac{2}{\gamma}\ln\!\left(1 + \frac{\gamma}{k}\right), \qquad
\text{bid} = r - \tfrac{\delta}{2},\;\; \text{ask} = r + \tfrac{\delta}{2}
```

**Reward math** (Polymarket's [liquidity-rewards formula](https://docs.polymarket.com/market-makers/liquidity-rewards.md)). Each order at distance *s* from the mid, within the max spread *v*, scores:

```math
S(v, s) = \left(\frac{v - s}{v}\right)^{2} b
```

```math
Q_{\min} =
\begin{cases}
\max\!\big(\min(Q_{\text{one}}, Q_{\text{two}}),\; \max(Q_{\text{one}}/c,\; Q_{\text{two}}/c)\big) & m \in [0.10, 0.90] \\[4pt]
\min(Q_{\text{one}}, Q_{\text{two}}) & \text{otherwise}
\end{cases}
```

Because the score is quadratic, quoting **1 ¢ from mid scores 4× more than 2 ¢**. Two-sided quotes score fully, one-sided quotes score only 1/*c* (with *c* = 3), and near the extremes only two-sided quotes count at all.

**Run it:** `cargo run -- 5`

```text
========================================================================
 STRATEGY 5 | Reward-aware market making (Avellaneda-Stoikov)
========================================================================
gamma 0.5 | sigma 0.0015/sqrt(s) | k 150 | tau 3600s | lot 100 sh | reward band +/-0.03, min 100 sh
Quotes at mid 0.50:
+-----------+-------------+--------+------+-------+
| inventory | reservation |    bid |  ask | Q_min |
+-----------+-------------+--------+------+-------+
| -600 sh   |      0.5243 |   0.49 | 0.54 |  14.8 |
| -300 sh   |      0.5121 |   0.49 | 0.53 |  14.8 |
| +0 sh     |      0.5000 |   0.49 | 0.51 |  44.4 |
| +300 sh   |      0.4879 |   0.47 | 0.51 |  14.8 |
| +600 sh   |      0.4757 |   0.46 | 0.51 |  14.8 |
| +1000 sh  |      0.4595 | pulled | 0.51 |  14.8 |
+-----------+-------------+--------+------+-------+

Simulation: 8h random-walk mid, Poisson fills, seed 11
+-----------------+-------+--------+-------------+-----------+-----------+--------+-----------+---------+
| quoting         | fills | volume | trading PnL | final inv | max |inv| | inv sd | avg Q_min | scoring |
+-----------------+-------+--------+-------------+-----------+-----------+--------+-----------+---------+
| naive symmetric |   512 |  51200 |    +$836.40 |      -800 |      1000 |    430 |      17.5 | 100.00% |
| A-S skewed      |   597 |  59700 |    +$750.99 |      +100 |       300 |     89 |      18.1 | 100.00% |
+-----------------+-------+--------+-------------+-----------+-----------+--------+-----------+---------+
```

**Reading the simulation.** Over the same 8-hour random walk, *naive* symmetric quoting kept the most spread but drifted to ±1,000 shares, the inventory cap. The *Avellaneda–Stoikov* quoter traded **more** volume, kept inventory within ±300 shares (**~5× lower** inventory standard deviation), and earned a slightly higher reward score. The integration test checks the inventory reduction across 8 seeds.

> [!IMPORTANT]
> The fill model is the classic A–S Poisson model, which has **no adverse selection**. In live markets the fills you get are disproportionately from better-informed traders (for example, the latency bots in strategy 4). That is exactly why inventory skew, quote pulling, and staying away from news events matter.

---

## 🧪 Test suite

`cargo test` runs **51 tests**: unit tests inside each module, plus one integration test file per strategy that checks the behaviour that matters for trading.

<details>
<summary><b>Full <code>cargo test</code> output</b> (click to expand)</summary>

```text
# src/lib.rs

test basket::tests::mint_and_sell_profits_from_rich_bids ... ok
test basket::tests::no_trade_when_fairly_priced ... ok
test basket::tests::respects_max_sets ... ok
test basket::tests::stops_at_marginal_breakeven ... ok
test book::tests::drops_invalid_levels ... ok
test book::tests::sorts_levels ... ok
test book::tests::sweeps_multiple_levels ... ok
test book::tests::too_thin_returns_none ... ok
test fees::tests::fee_is_symmetric ... ok
test fees::tests::kalshi_rounds_up_to_cent ... ok
test fees::tests::polymarket_matches_docs_table ... ok
test fees::tests::zero_is_zero ... ok
test math::tests::cdf_known_values ... ok
test math::tests::kelly_examples ... ok
test math::tests::normal_has_unit_variance ... ok
test math::tests::prob_above_is_half_at_the_money_short_dated ... ok
test math::tests::prob_above_monotone_in_spot ... ok
test math::tests::rng_is_deterministic ... ok
test report::tests::formats_money ... ok
test report::tests::table_aligns ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

# tests/cross_venue.rs

test argument_order_does_not_matter ... ok
test bigger_buffer_means_fewer_sets ... ok
test finds_yes_on_polymarket_no_on_kalshi ... ok
test large_resolution_buffer_blocks_the_trade ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

# tests/demo_output.rs

test every_strategy_reports_a_decision ... ok
test reports_are_reproducible ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.68s

# tests/dutch_book.rs

test buys_both_sides_when_asks_sum_below_one ... ok
test diagnostics_report_top_of_book_sums ... ok
test efficient_book_has_no_trade ... ok
test higher_fees_shrink_or_kill_the_trade ... ok
test mints_and_sells_when_bids_sum_above_one ... ok
test never_buys_more_than_the_thinnest_leg ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

# tests/fair_value.rs

test buys_down_symmetrically ... ok
test buys_up_when_spot_has_moved_and_quotes_are_stale ... ok
test higher_fees_filter_out_trades ... ok
test no_trade_when_market_is_fair ... ok
test simulation_is_deterministic ... ok
test stale_quotes_are_profitable_in_expectation ... ok
test zero_latency_means_zero_trades ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s

# tests/market_maker.rs

test flat_inventory_quotes_symmetrically_around_mid ... ok
test inventory_skew_reduces_inventory_risk_across_seeds ... ok
test long_inventory_lowers_reservation_and_quotes ... ok
test orders_below_min_size_do_not_score ... ok
test quotes_stay_on_the_book ... ok
test reward_score_matches_docs_formula ... ok
test side_is_pulled_at_inventory_cap ... ok
test single_sided_liquidity_scores_only_inside_10_90 ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

# tests/negrisk.rs

test buys_full_no_basket_when_no_side_is_cheap ... ok
test buys_full_yes_basket_when_overround_is_negative ... ok
test fees_can_erase_a_thin_overround ... ok
test single_outcome_is_not_an_event ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

</details>

| Area | What's verified |
|---|---|
| Order book | sorting, multi-level sweeps, too-thin books return `None`, invalid levels dropped |
| Fees | Polymarket formula matches the published fee table, symmetry around 50 ¢, Kalshi per-order cent rounding |
| Math | Φ(x) reference values, at-the-money digital ≈ 0.5, Kelly sizing, deterministic RNG with unit-variance normals |
| Strategies 1–3 | trades only when the post-fee edge clears the buffer, never sizes beyond the thinnest leg, accounting identity `payout − cost − fees = profit` |
| Strategy 4 | buys UP/DOWN symmetrically, no trade at fair prices, **0 lag → 0 trades**, higher fees filter out trades, deterministic simulation |
| Strategy 5 | inventory skew, inventory cap pulls a side, quotes stay inside [0.01, 0.99], reward formula and the 10–90 % single-sided rule, skew reduces inventory risk across seeds |
| Reports | every demo prints a decision, and reports are byte-for-byte reproducible |

CI runs `fmt`, `clippy -D warnings`, the tests and the demo on **Linux, macOS and Windows**.

---

## 🗂️ Project layout

```text
.
├── src/
│   ├── lib.rs              # crate root and re-exports
│   ├── book.rs             # OrderBook, Level, Fill (VWAP sweeps)
│   ├── fees.rs             # Polymarket & Kalshi taker-fee models
│   ├── math.rs             # Φ(x), digital fair value, Kelly, SplitMix64 RNG
│   ├── basket.rs           # generic "buy / mint-and-sell a basket" engine
│   ├── strategies/
│   │   ├── dutch_book.rs   # 1 · YES + NO ≠ 1
│   │   ├── negrisk.rs      # 2 · Σ outcomes ≠ 1
│   │   ├── cross_venue.rs  # 3 · Polymarket ⇄ Kalshi
│   │   ├── fair_value.rs   # 4 · digital-option pricing + latency Monte-Carlo
│   │   └── market_maker.rs # 5 · Avellaneda–Stoikov + liquidity-reward scoring
│   ├── scenarios.rs        # synthetic order-book snapshots used by the demos
│   ├── demo.rs             # human-readable reports (the logs in this README)
│   ├── report.rs           # ASCII tables & number formatting
│   └── main.rs             # `cargo run [-- 1..5]`
├── examples/               # one runnable example per strategy
├── tests/                  # one integration-test file per strategy
├── assets/                 # demo video, GIF preview, poster
├── docs/README.template.md # README source; logs are injected from real runs
├── scripts/build-readme.sh # regenerates README.md from cargo run / cargo test
└── .github/workflows/ci.yml
```

## 🔌 From research to production

The crate is designed to sit **between** your market-data layer and your execution layer:

```rust
use pm_strategies::{BasketConfig, FeeModel, OrderBook};
use pm_strategies::strategies::dutch_book;

// 1. Build books from the CLOB  (REST: GET /book?token_id=… · WS: "market" channel)
let yes = OrderBook::from_tuples(&[(0.45, 400.0)], &[(0.47, 120.0), (0.48, 300.0)]);
let no  = OrderBook::from_tuples(&[(0.48, 350.0)], &[(0.50, 200.0)]);

// 2. Ask the strategy for a fully-costed plan
let cfg = BasketConfig { max_sets: 500.0, min_profit_per_set: 0.01 };
if let Some(opp) = dutch_book::scan(&yes, &no, FeeModel::POLY_LOW, cfg) {
    // 3. Hand opp.trade.legs to your signer / router (FOK orders), then merge or redeem
    println!("{:?}: {} sets, +${:.2}", opp.direction, opp.trade.sets, opp.trade.profit);
}
```

Checklist before going live:

- [ ] Replace `scenarios.rs` with live books from the CLOB WebSocket, and drop updates that arrive out of sequence.
- [ ] Read each market's **fee rate**, **tick size**, **min order size** and **reward settings** from the API. Don't hard-code them.
- [ ] Send arbitrage legs as **FOK/IOC** and handle partial fills (unwind or hedge the leftover leg).
- [ ] For cross-venue trades, compare the **resolution rules** word for word before trading.
- [ ] Add kill switches: max position, max daily loss, and a stale-data timeout.
- [ ] Start with small size. Log every decision, including *why you didn't trade*.

---

## 📚 Research & sources

- Saguillo et al., *Unravelling the Probabilistic Forest: Arbitrage in Prediction Markets*, [arXiv:2508.03474](https://arxiv.org/abs/2508.03474) (AFT 2025): market-rebalancing vs combinatorial arbitrage on Polymarket, ≈ $40M realised.
- Polymarket docs: [Trading fees](https://docs.polymarket.com/trading/fees.md) · [Liquidity rewards](https://docs.polymarket.com/market-makers/liquidity-rewards.md)
- Avellaneda, M. & Stoikov, S. (2008). *High-frequency trading in a limit order book*. Quantitative Finance 8(3).
- Kelly, J. L. (1956). *A New Interpretation of Information Rate*. Bell System Technical Journal.
- Flashbots forum: [Arbitrage in prediction markets: strategies, impact and open questions](https://collective.flashbots.net/t/arbitrage-in-prediction-markets-strategies-impact-and-open-questions/5198)
- Practitioner write-ups on [15-minute latency arbitrage](https://dev.to/benjamin_cup/latency-arbitrage-in-15-minute-crypto-markets-building-a-polymarket-trading-edge-2026-4f63) and [Polymarket × Kalshi arbitrage](https://dev.to/benjamin_cup/polymarket-x-kalshi-arbitrage-27di)

## 📄 License

[MIT](LICENSE). Use it, fork it, learn from it. If it helps you, a ⭐ is appreciated.
