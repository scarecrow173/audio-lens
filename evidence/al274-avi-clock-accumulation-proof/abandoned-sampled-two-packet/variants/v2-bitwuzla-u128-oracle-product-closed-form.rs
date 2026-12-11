// abandoned harness variant v2 — u128 oracle + product-form closed-form
// cross-check ("積形閉形式 total == (advance1+advance2)*ss + remainder2").
// Reconstructed from the ledger/boundary-analysis description; no GOTO
// binary or raw log survives for this variant (its per-variant log was
// overwritten by later bitwuzla variants sharing the same LOG_DIR file
// name). Oracle arithmetic mirrors the committed 1-packet sampled proofs
// (u128 numerator/divisor/quotient/remainder); the closed-form assert is
// the same product form as v4/v5 but evaluated entirely in u128, so
// `divisor` (already u128::from(sample_size)) is used directly.
// Originally attempted under solver=bitwuzla on 2026-12-11 (raw log
// lost); re-measured under the same solver and 600s budget when this
// evidence was assembled.
    #[kani::proof]
    #[kani::solver(bitwuzla)]
    fn avi_stream_clock_two_packet_sampled_exact() {
        let scale: u32 = kani::any();
        let sample_size: u32 = kani::any();
        kani::assume(sample_size != 0);
        let body_len1: u32 = kani::any();
        let body_len2: u32 = kani::any();
        let tick: i64 = kani::any();
        let initial_remainder: u128 = kani::any();
        kani::assume(initial_remainder < u128::from(sample_size));
        let clock = AviStreamClock {
            tick,
            remainder: initial_remainder,
        };

        let actual = match avi_stream_clock_step(scale, sample_size, body_len1 as usize, clock) {
            Ok((returned1, post1)) => {
                match avi_stream_clock_step(scale, sample_size, body_len2 as usize, post1) {
                    Ok((returned2, post2)) => Ok((returned1, returned2, post2)),
                    Err(error) => Err(error),
                }
            }
            Err(error) => Err(error),
        };

        let divisor = u128::from(sample_size);
        let numerator1 = u128::from(body_len1) * u128::from(scale) + initial_remainder;
        let advance1 = numerator1 / divisor;
        let remainder1 = numerator1 % divisor;
        let expected = if advance1 > i64::MAX as u128 {
            Err(AviStreamClockError::ClockAdvance)
        } else {
            match tick.checked_add(advance1 as i64) {
                None => Err(AviStreamClockError::ClockAdd),
                Some(tick1) => {
                    let numerator2 = u128::from(body_len2) * u128::from(scale) + remainder1;
                    let advance2 = numerator2 / divisor;
                    let remainder2 = numerator2 % divisor;
                    let total = (u128::from(body_len1) + u128::from(body_len2)) * u128::from(scale)
                        + initial_remainder;
                    assert!(total == (advance1 + advance2) * divisor + remainder2);
                    if advance2 > i64::MAX as u128 {
                        Err(AviStreamClockError::ClockAdvance)
                    } else {
                        match tick1.checked_add(advance2 as i64) {
                            None => Err(AviStreamClockError::ClockAdd),
                            Some(tick2) => Ok((
                                tick,
                                tick1,
                                AviStreamClock {
                                    tick: tick2,
                                    remainder: remainder2,
                                },
                            )),
                        }
                    }
                }
            }
        };
        assert_eq!(actual, expected);
    }
