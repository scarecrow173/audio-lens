//! Issue #464: human-reviewed staged capture を製品 baseline へ昇格する
//! interactive approval lane。比較 lane とは別 test target に分離し、
//! `--ignored` の実画面比較が承認 env の有無で失敗しないようにする。

#![cfg(feature = "gpui-real")]

mod common;

use common::theme_source::{
    APPROVE_ENV, approval_from_env, baseline_root, evidence_root, promote_staged_candidate,
    repo_sha, strict_mode,
};

#[test]
#[ignore = "interactive Windows desktop approval only"]
fn theme_source_real_approval() {
    assert_eq!(
        std::env::var(APPROVE_ENV).as_deref(),
        Ok("1"),
        "set {APPROVE_ENV}=1 explicitly to promote a reviewed staged candidate"
    );
    let mode = strict_mode();
    let approval = approval_from_env();
    let expected_repo_sha = repo_sha().expect("approval requires the current checkout repo_sha");
    let path = promote_staged_candidate(
        &evidence_root().join("candidates").join(mode.as_str()),
        &baseline_root(),
        mode,
        approval,
        &expected_repo_sha,
    )
    .unwrap_or_else(|error| panic!("approve {} candidate: {error}", mode.as_str()));
    eprintln!("approved {} baseline: {}", mode.as_str(), path.display());
}
