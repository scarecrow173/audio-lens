//! AudioLens product semantics for non-finite decoded PCM.
//!
//! Ruviform owns the policy vocabulary and the scan mechanism.
//! AudioLens keeps the analysis artifact unchanged (`Propagate`) and assigns
//! product meaning at the consumer boundary: NaN is missing data, signed
//! infinities are invalid observations, and finite samples (including ±0 and
//! subnormals) are valid f64 analysis support.

use ruviform_audio_core::{NonFiniteOutcome, NonFinitePolicy, NonFiniteSampleKind};
use ruviform_dsp::scan_planar_f64_detailed;

/// Policy selected when decoded input is prepared for analysis.
///
/// The artifact is never rewritten. Downstream algorithms therefore keep
/// their own IEEE propagation behavior, while explicit input-quality records
/// use the missing/valid accounting in this module.
pub const DECODED_INPUT_POLICY: NonFinitePolicy = NonFinitePolicy::Propagate;

/// Outcome observed at the decoded-input boundary.
pub const DECODED_INPUT_OUTCOME: NonFiniteOutcome = NonFiniteOutcome::Propagated;

fn policy_name(policy: NonFinitePolicy) -> &'static str {
    match policy {
        NonFinitePolicy::Propagate => "propagate",
        NonFinitePolicy::Reject => "reject",
        NonFinitePolicy::Replace => "replace",
        _ => "unknown",
    }
}

fn outcome_name(outcome: NonFiniteOutcome) -> &'static str {
    match outcome {
        NonFiniteOutcome::Propagated => "propagated",
        NonFiniteOutcome::Rejected => "rejected",
        NonFiniteOutcome::Replaced => "replaced",
        _ => "unknown",
    }
}

/// Serialized product-meaning identifier written into feature params.
pub const DECODED_INPUT_SEMANTICS: &str = "nan_missing_invalid_infinity_propagate_f64";

/// Half-open sample range `[start, end)` carrying one non-finite kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NonFiniteEvent {
    /// First sample index in the channel.
    pub start: u64,
    /// Exclusive end sample index in the channel.
    pub end: u64,
    /// Ruviform classification of every sample in the range.
    pub kind: NonFiniteSampleKind,
}

/// Per-channel non-finite accounting for decoded PCM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonFiniteChannelScan {
    /// Zero-based channel index.
    pub channel: u16,
    /// Total samples inspected in this channel.
    pub scanned_samples: u64,
    /// Finite samples available as valid f64 analysis support.
    pub valid_samples: u64,
    /// NaN samples; AudioLens treats these as missing observations.
    pub nan_missing_samples: u64,
    /// Positive-infinity samples.
    pub positive_infinity_samples: u64,
    /// Negative-infinity samples.
    pub negative_infinity_samples: u64,
    /// Kind-classified contiguous half-open ranges in sample order.
    pub events: Vec<NonFiniteEvent>,
}

impl NonFiniteEvent {
    /// Stable artifact encoding for the event kind.
    pub fn kind_code(&self) -> u8 {
        match self.kind {
            NonFiniteSampleKind::Nan => 1,
            NonFiniteSampleKind::PositiveInfinity => 2,
            NonFiniteSampleKind::NegativeInfinity => 3,
            _ => 0,
        }
    }
}

impl NonFiniteChannelScan {
    /// Empty-channel scan.
    fn empty(channel: u16) -> Self {
        Self {
            channel,
            scanned_samples: 0,
            valid_samples: 0,
            nan_missing_samples: 0,
            positive_infinity_samples: 0,
            negative_infinity_samples: 0,
            events: Vec::new(),
        }
    }

    /// Feature-record params shared by all non-finite-aware records.
    pub fn params_json(&self) -> serde_json::Value {
        serde_json::json!({
            "non_finite_policy": policy_name(DECODED_INPUT_POLICY),
            "non_finite_outcome": outcome_name(DECODED_INPUT_OUTCOME),
            "non_finite_product_semantics": DECODED_INPUT_SEMANTICS,
            "scanned_samples": self.scanned_samples,
            "valid_samples": self.valid_samples,
            "nan_missing_samples": self.nan_missing_samples,
            "positive_infinity_samples": self.positive_infinity_samples,
            "negative_infinity_samples": self.negative_infinity_samples,
        })
    }
}

/// Scan one decoded channel. The Ruviform detailed scan owns IEEE
/// classification, shape validation, and planar index ordering. AudioLens only
/// maps those positions into the product artifact's kind-classified ranges.
pub fn scan_channel(samples: &[f64], channel: u16) -> NonFiniteChannelScan {
    if samples.is_empty() {
        return NonFiniteChannelScan::empty(channel);
    }
    let details = scan_planar_f64_detailed(samples, 1)
        .expect("one non-empty channel is a valid planar block");
    let affected = details.kind_counts.total();
    let mut out = NonFiniteChannelScan {
        channel,
        scanned_samples: samples.len() as u64,
        valid_samples: (samples.len() - affected) as u64,
        nan_missing_samples: details.kind_counts.nan as u64,
        positive_infinity_samples: details.kind_counts.positive_infinity as u64,
        negative_infinity_samples: details.kind_counts.negative_infinity as u64,
        events: Vec::new(),
    };
    for location in details.locations {
        debug_assert_eq!(location.channel, 0);
        let index = location.frame as u64;
        match out.events.last_mut() {
            Some(last) if last.kind == location.kind && last.end == index => last.end += 1,
            _ => out.events.push(NonFiniteEvent {
                start: index,
                end: index + 1,
                kind: location.kind,
            }),
        }
    }
    debug_assert_eq!(details.scan.non_finite_samples, affected);
    debug_assert_eq!(
        details.scan.first_sample.map(|first| first.frame as u64),
        out.events.first().map(|first| first.start)
    );
    out
}

/// Scan every channel in deinterleaved decoded PCM.
pub fn scan_channels(channel_samples: &[Vec<f64>]) -> Vec<NonFiniteChannelScan> {
    channel_samples
        .iter()
        .enumerate()
        .map(|(channel, samples)| scan_channel(samples, channel as u16))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_compresses_kinds_and_counts_finite_support() {
        let scan = scan_channel(
            &[
                0.0,
                -0.0,
                f64::from_bits(1),
                f64::NAN,
                f64::NAN,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
                1.0,
            ],
            1,
        );
        assert_eq!(scan.scanned_samples, 9);
        assert_eq!(scan.valid_samples, 4);
        assert_eq!(scan.nan_missing_samples, 2);
        assert_eq!(scan.positive_infinity_samples, 1);
        assert_eq!(scan.negative_infinity_samples, 2);
        assert_eq!(
            scan.events,
            vec![
                NonFiniteEvent {
                    start: 3,
                    end: 5,
                    kind: NonFiniteSampleKind::Nan
                },
                NonFiniteEvent {
                    start: 5,
                    end: 6,
                    kind: NonFiniteSampleKind::PositiveInfinity
                },
                NonFiniteEvent {
                    start: 6,
                    end: 8,
                    kind: NonFiniteSampleKind::NegativeInfinity
                },
            ]
        );
    }
}
