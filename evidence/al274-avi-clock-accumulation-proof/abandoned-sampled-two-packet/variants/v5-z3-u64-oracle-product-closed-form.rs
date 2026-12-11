// abandoned harness variant v5 — reconstructed from the surviving CBMC GOTO
// binary (target/kani/.../al_media-6a1c23afc60c5d13__RNvNtNtCsagM2MKksdvB_8al_media3avi6proofs41avi_stream_clock_two_packet_sampled_exact.out,
// WSL mirror ~/.cache/al-formal-kani/src/target/, mtime 2026-12-11 18:22 JST).
// This variant is the u64-oracle + product-form closed-form harness that was
// measured under solver=z3 (and identically under solver=cvc5 — the
// #[kani::solver] attribute does not affect the generated GOTO program).
// Inserted into crates/al-media/src/avi.rs `mod proofs` for the trial runs
// on 2026-12-11; removed before the slice was re-scoped.
    #[kani::proof]
    #[kani::solver(z3)]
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

        // u64 oracle: for every input in this domain
        // body_len*scale+remainder <= (u32::MAX)^2 + (u32::MAX-1)
        //                     < u64::MAX,
        // so the u64 numerator/quotient/remainder computed below are
        // bit-identical to the u128 oracle used by the 1-packet proofs.
        let divisor = u64::from(sample_size);
        let numerator1 = u64::from(body_len1) * u64::from(scale) + initial_remainder as u64;
        let advance1 = numerator1 / divisor;
        let remainder1 = numerator1 % divisor;
        let expected = if advance1 > i64::MAX as u64 {
            Err(AviStreamClockError::ClockAdvance)
        } else {
            match tick.checked_add(advance1 as i64) {
                None => Err(AviStreamClockError::ClockAdd),
                Some(tick1) => {
                    let numerator2 = u64::from(body_len2) * u64::from(scale) + remainder1;
                    let advance2 = numerator2 / divisor;
                    let remainder2 = numerator2 % divisor;
                    let total = (u128::from(body_len1) + u128::from(body_len2)) * u128::from(scale)
                        + initial_remainder;
                    assert!(
                        total ==
                        (u128::from(advance1) + u128::from(advance2)) * u128::from(sample_size) +
                        u128::from(remainder2)
                    );
                    if advance2 > i64::MAX as u64 {
                        Err(AviStreamClockError::ClockAdvance)
                    } else {
                        match tick1.checked_add(advance2 as i64) {
                            None => Err(AviStreamClockError::ClockAdd),
                            Some(tick2) => Ok((
                                tick,
                                tick1,
                                AviStreamClock {
                                    tick: tick2,
                                    remainder: u128::from(remainder2),
                                },
                            )),
                        }
                    }
                }
            }
        };
        assert_eq!(actual, expected);
    }
