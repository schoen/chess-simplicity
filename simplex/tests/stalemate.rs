//! Spends the stalemate-claim program on a regtest node for every case in
//! `fixtures/stalemate.txt`. `tests/rules.rs` runs the same cases without a
//! node.
//!
//! The program checks only a claim's precondition, that the claimant isn't
//! in check; it can't prove that no legal move exists. A valid claim must be
//! accepted, and for an invalid one the program must reject the spend.

use chess_simplex::fixtures::claim_case;
use chess_simplex::programs::{CHESS_STALEMATE_SOURCE, expect_accepted, expect_rejected, load_program};

fn spend(context: &simplex::elements::TestContext, name: &str) {
    let case = claim_case(name);
    let program = load_program(context, CHESS_STALEMATE_SOURCE);
    let witness = case.witness(&program);
    if case.valid {
        expect_accepted(context, &program, witness);
    } else {
        expect_rejected(context, &program, witness);
    }
}

#[simplex::test]
fn valid_claim_genuine_stalemate(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    spend(&context, "valid_claim_genuine_stalemate");
    Ok(())
}

#[simplex::test]
fn valid_claim_precondition_met_but_actually_refutable(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    spend(&context, "valid_claim_precondition_met_but_actually_refutable");
    Ok(())
}

#[simplex::test]
fn invalid_claim_while_in_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    spend(&context, "invalid_claim_while_in_check");
    Ok(())
}
