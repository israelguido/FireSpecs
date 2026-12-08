use std::collections::BTreeMap;

use firespecs::config::{Config, ModelPrice, Price};
use firespecs::plan_metrics::Cost;
use firespecs::pricing::{self, Estimate};
use firespecs::usage::{Collected, ModelUsage};

fn collected(models: &[(&str, ModelUsage)]) -> Collected {
    Collected {
        by_model: models.iter().map(|(m, u)| ((*m).to_owned(), *u)).collect(),
        ..Collected::default()
    }
}

fn usage(input: u64, output: u64, w5: u64, w1h: u64, read: u64) -> ModelUsage {
    ModelUsage {
        input,
        output,
        cache_write_5m: w5,
        cache_write_1h: w1h,
        cache_read: read,
    }
}

fn estimate(models: &[(&str, ModelUsage)]) -> Estimate {
    pricing::estimate(&collected(models), &pricing::built_in())
}

const M: u64 = 1_000_000;

#[test]
fn one_model_input_and_output() {
    // Opus 5.5: $4 in + $20 out per million.
    let e = estimate(&[("claude-opus-5-5", usage(M, M, 0, 0, 0))]);
    assert_eq!(e.cost, Cost::Cents(2400));
    assert!(e.unpriced.is_empty());
    assert_eq!(e.cost.to_string(), "~$24.00");
}

#[test]
fn several_models_are_summed() {
    // Opus 5.5 1M input ($4) + Haiku 4.5 1M output ($5) + Sonnet 5.5 2M input ($4).
    let e = estimate(&[
        ("claude-opus-5-5", usage(M, 0, 0, 0, 0)),
        ("claude-haiku-4-5", usage(0, M, 0, 0, 0)),
        ("claude-sonnet-5-5", usage(2 * M, 0, 0, 0, 0)),
    ]);
    assert_eq!(e.cost, Cost::Cents(1300));
}

#[test]
fn cache_writes_5m_and_1h_and_reads_have_their_own_prices() {
    // Opus 5.5: write 5 min $5, write 1 h $8, read $0.20.
    let e = estimate(&[("claude-opus-5-5", usage(0, 0, M, 0, 0))]);
    assert_eq!(e.cost, Cost::Cents(500));
    let e = estimate(&[("claude-opus-5-5", usage(0, 0, 0, M, 0))]);
    assert_eq!(e.cost, Cost::Cents(800));
    let e = estimate(&[("claude-opus-5-5", usage(0, 0, 0, 0, M))]);
    assert_eq!(e.cost, Cost::Cents(20));
    let e = estimate(&[("claude-opus-5-5", usage(0, 0, M, M, M))]);
    assert_eq!(e.cost, Cost::Cents(1320));
}

#[test]
fn model_without_price_gives_unknown_and_a_warning() {
    let e = estimate(&[
        ("claude-opus-5-5", usage(M, 0, 0, 0, 0)),
        ("acme-model-9", usage(10, 0, 0, 0, 0)),
    ]);
    assert_eq!(e.cost, Cost::Unknown);
    assert_eq!(e.cost.to_string(), "?");
    assert_eq!(e.unpriced, vec!["acme-model-9".to_owned()]);
    let warnings = e.warnings();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("`acme-model-9`"), "{}", warnings[0]);
    assert!(
        warnings[0].contains("[pricing.\"acme-model-9\"]"),
        "{}",
        warnings[0]
    );
}

#[test]
fn model_without_tokens_needs_no_price() {
    let e = estimate(&[
        ("claude-opus-5-5", usage(M, 0, 0, 0, 0)),
        ("<synthetic>", usage(0, 0, 0, 0, 0)),
    ]);
    assert_eq!(e.cost, Cost::Cents(400));
    assert!(e.warnings().is_empty());
}

#[test]
fn nothing_collected_costs_zero() {
    assert_eq!(estimate(&[]).cost, Cost::Cents(0));
}

#[test]
fn rounds_to_the_nearest_cent_half_up() {
    // 1,249 tokens x $4/M = $0.004996 -> 0 cents; 1,250 -> $0.005 -> 1 cent.
    let e = estimate(&[("claude-opus-5-5", usage(1_249, 0, 0, 0, 0))]);
    assert_eq!(e.cost, Cost::Cents(0));
    let e = estimate(&[("claude-opus-5-5", usage(1_250, 0, 0, 0, 0))]);
    assert_eq!(e.cost, Cost::Cents(1));
    // Rounding happens once, on the total, not per model or token kind:
    // 2 x $0.004 = $0.008 -> 1 cent (per-part rounding would give 0).
    let e = estimate(&[
        ("claude-opus-5-5", usage(1_000, 0, 0, 0, 0)),
        ("claude-opus-4-8", usage(800, 0, 0, 0, 0)),
    ]);
    assert_eq!(e.cost, Cost::Cents(1));
}

#[test]
fn large_counts_do_not_overflow() {
    let e = estimate(&[("claude-fable-5-2", usage(u64::MAX / 2, 0, 0, 0, 0))]);
    assert!(matches!(e.cost, Cost::Cents(c) if c > 0));
}

#[test]
fn dated_model_names_fall_back_to_the_undated_price() {
    let prices = pricing::built_in();
    let base = pricing::lookup(&prices, "claude-haiku-4-5").unwrap();
    assert_eq!(
        pricing::lookup(&prices, "claude-haiku-4-5-20251001"),
        Some(base)
    );
    assert_eq!(
        pricing::lookup(&prices, "claude-haiku-4-5@20251001"),
        Some(base)
    );
    assert_eq!(pricing::lookup(&prices, "claude-haiku-4-5-2025"), None);
    assert_eq!(pricing::lookup(&prices, "unknown"), None);
}

#[test]
fn built_in_prices_match_the_official_page() {
    let prices = pricing::built_in();
    let p = |usd: f64| Price::from_usd(usd).unwrap();
    assert_eq!(
        prices["claude-opus-5-5"],
        ModelPrice {
            input: p(4.0),
            output: p(20.0),
            cache_write_5m: p(5.0),
            cache_write_1h: p(8.0),
            cache_read: p(0.20),
        }
    );
    assert_eq!(prices["claude-haiku-5-5"].cache_write_5m, p(0.125));
    assert_eq!(prices["claude-haiku-5-5"].cache_read, p(0.01));
    assert_eq!(prices["claude-sonnet-4-6"].cache_write_5m, p(3.75));
    assert_eq!(prices["claude-fable-5-1"].cache_read, p(0.25));
    assert_eq!(pricing::PRICING_CHECKED, "2026-12-08");
    assert!(pricing::PRICING_SOURCE.starts_with("https://platform.claude.com/"));
}

const OVERRIDE: &str = r#"
[pricing."claude-opus-5-5"]
input = 1
output = 2
cache_write_5m = 3
cache_write_1h = 4
cache_read = 0.5

[pricing."acme-model-9"]
input = 0.25
output = 1.5
cache_write_5m = 0
cache_write_1h = 0
cache_read = 0
"#;

#[test]
fn config_pricing_overrides_and_adds_models() {
    let config = Config::parse(OVERRIDE, "test").unwrap();
    let prices = pricing::prices(&config);
    assert_eq!(
        prices["claude-opus-5-5"].input,
        Price::from_usd(1.0).unwrap()
    );
    assert_eq!(prices["claude-opus-5-5"].cache_read.micros(), 500_000);
    // Untouched built-ins stay.
    assert_eq!(
        prices["claude-haiku-4-5"].output,
        Price::from_usd(5.0).unwrap()
    );

    let c = collected(&[
        ("claude-opus-5-5", usage(M, M, 0, 0, 0)),  // $1 + $2
        ("acme-model-9", usage(4 * M, 0, 0, 0, 0)), // $1
    ]);
    assert_eq!(pricing::estimate(&c, &prices).cost, Cost::Cents(400));
}

#[test]
fn config_pricing_rejects_bad_tables() {
    let cases = [
        ("missing field", "[pricing.\"m\"]\ninput = 1\noutput = 1\ncache_write_5m = 1\ncache_write_1h = 1\n", "cache_read"),
        ("unknown field", "[pricing.\"m\"]\ninput = 1\noutput = 1\ncache_write_5m = 1\ncache_write_1h = 1\ncache_read = 1\nbatch = 1\n", "batch"),
        ("negative", "[pricing.\"m\"]\ninput = -1\noutput = 1\ncache_write_5m = 1\ncache_write_1h = 1\ncache_read = 1\n", "invalid price"),
        ("text", "[pricing.\"m\"]\ninput = \"4\"\noutput = 1\ncache_write_5m = 1\ncache_write_1h = 1\ncache_read = 1\n", "USD per million tokens"),
    ];
    for (name, text, needle) in cases {
        let err = Config::parse(text, "firespecs.toml")
            .unwrap_err()
            .to_string();
        assert!(err.contains(needle), "{name}: {err}");
    }
}

#[test]
fn default_config_has_no_pricing_tables() {
    let config = Config::default();
    assert!(config.pricing.is_empty());
    assert_eq!(pricing::prices(&config), pricing::built_in());
    let _: BTreeMap<String, ModelPrice> = pricing::built_in();
}
