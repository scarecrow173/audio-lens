// abandoned harness variant v3 — u64 oracle (same proven-equivalent
// reduction as v4/v5) but WITHOUT the closed-form cross-check assert:
// the oracle only replays the two production steps sequentially.
// Reconstructed from the ledger/boundary-analysis description
// ("u64 oracle（body_len*scale+remainder < u64::MAX の証明済み等価縮約）
// + 閉形式なし逐次 oracle") and the surviving bitwuzla raw log fingerprint
// (200 VCC / 62 remaining / 6223 program steps — 14 fewer VCCs and 339 fewer
// steps than the v4/v5 closed-form variant, consistent with the removed
// u128 closed-form block). No GOTO binary survives for this variant; its
// identity is established by the surviving bitwuzla raw log fingerprint
// match (200 VCC / 62 remaining / 6223 program steps reproduced exactly
// by this source — see ../fingerprint-v3/). Originally attempted under
// solver=bitwuzla on 2026-12-11.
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
