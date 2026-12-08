//! Estimated cost in USD of the tokens collected by [`crate::usage`].
//!
//! The figure is an **estimate**: it applies API list prices, which is not
//! what a subscription plan bills, and it ignores modifiers the session logs
//! do not let us apply exactly (fast mode, US-only inference, Batch API, and
//! the higher price of Claude Haiku 5.5 for prompts over 100,000 tokens).
//!
//! Built-in prices come from the official pricing page, checked on
//! 2026-12-08: <https://platform.claude.com/docs/en/about-claude/pricing>.
//! A `[pricing."<model>"]` table in `firespecs.toml` replaces the built-in
//! price of that model or adds a new one.

use std::collections::BTreeMap;

use crate::config::{Config, ModelPrice, Price};
use crate::plan_metrics::Cost;
use crate::usage::{Collected, ModelUsage};

/// Date the built-in prices were checked against [`PRICING_SOURCE`].
pub const PRICING_CHECKED: &str = "2026-12-08";

/// Official pricing page the built-in prices come from.
pub const PRICING_SOURCE: &str = "https://platform.claude.com/docs/en/about-claude/pricing";

/// Model name, then USD per million tokens: input, output, 5 min cache
/// write, 1 h cache write, cache read. Values in micro-dollars.
const BUILT_IN: &[(&str, [u64; 5])] = &[
    ("claude-fable-5-2", usd([8.0, 40.0, 10.0, 16.0, 0.20])),
    ("claude-mythos-5-2", usd([8.0, 40.0, 10.0, 16.0, 0.20])),
    ("claude-fable-5-1", usd([10.0, 50.0, 12.50, 20.0, 0.25])),
    ("claude-mythos-5-1", usd([10.0, 50.0, 12.50, 20.0, 0.25])),
    ("claude-fable-5", usd([10.0, 50.0, 12.50, 20.0, 1.0])),
    ("claude-opus-5-5", usd([4.0, 20.0, 5.0, 8.0, 0.20])),
    ("claude-opus-5", usd([5.0, 25.0, 6.25, 10.0, 0.50])),
    ("claude-opus-4-8", usd([5.0, 25.0, 6.25, 10.0, 0.50])),
    ("claude-opus-4-7", usd([5.0, 25.0, 6.25, 10.0, 0.50])),
    ("claude-opus-4-6", usd([5.0, 25.0, 6.25, 10.0, 0.50])),
    ("claude-opus-4-5", usd([5.0, 25.0, 6.25, 10.0, 0.50])),
    ("claude-sonnet-5-5", usd([2.0, 10.0, 2.50, 4.0, 0.10])),
    ("claude-sonnet-5", usd([2.0, 10.0, 2.50, 4.0, 0.20])),
    ("claude-sonnet-4-6", usd([3.0, 15.0, 3.75, 6.0, 0.30])),
    ("claude-sonnet-4-5", usd([3.0, 15.0, 3.75, 6.0, 0.30])),
    // Prompts up to 100,000 tokens; longer prompts cost 5x (see module docs).
    ("claude-haiku-5-5", usd([0.10, 0.50, 0.125, 0.20, 0.01])),
    ("claude-haiku-4-5", usd([1.0, 5.0, 1.25, 2.0, 0.10])),
];

const fn usd(prices: [f64; 5]) -> [u64; 5] {
    let mut out = [0u64; 5];
    let mut i = 0;
    while i < 5 {
        // Round to the nearest micro-dollar (all prices are positive).
        out[i] = (prices[i] * 1_000_000.0 + 0.5) as u64;
        i += 1;
    }
    out
}

/// Built-in prices, by model name.
pub fn built_in() -> BTreeMap<String, ModelPrice> {
    BUILT_IN
        .iter()
        .map(|(model, p)| {
            let price = |i: usize| Price::from_micros(p[i]);
            let model_price = ModelPrice {
                input: price(0),
                output: price(1),
                cache_write_5m: price(2),
                cache_write_1h: price(3),
                cache_read: price(4),
            };
            ((*model).to_owned(), model_price)
        })
        .collect()
}

/// Built-in prices with the `[pricing]` tables of `config` laid over them.
pub fn prices(config: &Config) -> BTreeMap<String, ModelPrice> {
    let mut prices = built_in();
    prices.extend(config.pricing.iter().map(|(m, p)| (m.clone(), *p)));
    prices
}

/// Price of `model`. A dated name (`claude-haiku-4-5-20251001`,
/// `claude-opus-4-5@20251101`) falls back to its undated name.
pub fn lookup<'a>(prices: &'a BTreeMap<String, ModelPrice>, model: &str) -> Option<&'a ModelPrice> {
    prices.get(model).or_else(|| prices.get(undated(model)?))
}

fn undated(model: &str) -> Option<&str> {
    let (base, date) = model.rsplit_once(['-', '@'])?;
    (date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit())).then_some(base)
}

/// Result of [`estimate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Estimate {
    /// `Cost::Cents` when every model with tokens has a price, else
    /// `Cost::Unknown`.
    pub cost: Cost,
    /// Models with tokens but no price, sorted.
    pub unpriced: Vec<String>,
}

impl Estimate {
    /// One warning line per model without a price.
    pub fn warnings(&self) -> Vec<String> {
        self.unpriced
            .iter()
            .map(|model| {
                format!(
                    "warning: no price for model `{model}`; cost shown as `?`. \
                     Add [pricing.\"{model}\"] to firespecs.toml"
                )
            })
            .collect()
    }
}

/// Estimated cost of `collected`: for each model, tokens of each kind times
/// that kind's price, summed and rounded to the nearest cent (half up).
/// Models with no tokens (such as Claude Code's `<synthetic>` entries) need
/// no price.
pub fn estimate(collected: &Collected, prices: &BTreeMap<String, ModelPrice>) -> Estimate {
    // Unit: tokens x micro-USD per million tokens = 1e-12 USD.
    let mut total: u128 = 0;
    let mut unpriced = Vec::new();
    for (model, usage) in &collected.by_model {
        if usage.total() == 0 {
            continue;
        }
        match lookup(prices, model) {
            Some(price) => total += model_cost(usage, price),
            None => unpriced.push(model.clone()),
        }
    }
    let cost = if unpriced.is_empty() {
        const PER_CENT: u128 = 10_000_000_000; // 1e-2 USD / 1e-12 USD
        Cost::Cents(((total + PER_CENT / 2) / PER_CENT) as u64)
    } else {
        Cost::Unknown
    };
    Estimate { cost, unpriced }
}

fn model_cost(u: &ModelUsage, p: &ModelPrice) -> u128 {
    let part = |tokens: u64, price: Price| u128::from(tokens) * u128::from(price.micros());
    part(u.input, p.input)
        + part(u.output, p.output)
        + part(u.cache_write_5m, p.cache_write_5m)
        + part(u.cache_write_1h, p.cache_write_1h)
        + part(u.cache_read, p.cache_read)
}
