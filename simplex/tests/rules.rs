//! Unit tests of the chess rules, run without a node (`simplex test --unit`).
//!
//! The cases come from `fixtures/moves.txt` and `fixtures/stalemate.txt`.
//! Each section of a fixture file is one test, which compiles its program
//! once and runs every case in the section, so sections run in parallel
//! with `--test-threads`. A test lists every case whose outcome is wrong.
//!
//! A legal move sequence must be accepted. An illegal one must be rejected
//! by the program itself: a failed assertion, an explicit failure or an
//! unwrap of `None`, and not, for example, a witness that doesn't fit its
//! budget.

use chess_simplex::board_literal::moves;
use chess_simplex::fixtures::{ClaimCase, MoveCase, claim_cases, move_cases};
use chess_simplex::programs::{CHESS_SOURCE, CHESS_STALEMATE_SOURCE, compile};
use chess_simplex::witness::ChessWitness;
use simplex::elements::{Program, TestContext, UnitMode};
use simplex::{Outcome, Rejection};

/// The sections of `fixtures/moves.txt`, one test each.
const MOVE_SECTIONS: [&str; 7] = ["pieces", "pawns", "promotion", "en_passant", "castling", "king_safety", "sequences"];

/// The sections of `fixtures/stalemate.txt`, one test each.
const CLAIM_SECTIONS: [&str; 1] = ["claims"];

/// Whether `outcome` matches a case that the program must accept (`accept`) or reject.
fn outcome_fits(outcome: Outcome, accept: bool) -> bool {
    match outcome {
        Outcome::Accepted => accept,
        Outcome::Rejected(Rejection::Assertion | Rejection::Panic | Rejection::Unwrap) => !accept,
        Outcome::Rejected(_) => false,
    }
}

/// Runs each case with `run`, and panics listing every case whose outcome is wrong.
fn check_all<C>(
    context: &TestContext<UnitMode>,
    program: &Program,
    cases: &[C],
    describe: impl Fn(&C) -> (&str, bool, ChessWitness),
) {
    assert!(!cases.is_empty(), "the section has no cases");
    let mut failures = Vec::new();
    for case in cases {
        let (name, accept, witness) = describe(case);
        let expected = if accept { "accepted" } else { "rejected by the program" };
        match context.run(program, witness) {
            Ok(outcome) if outcome_fits(outcome, accept) => {}
            Ok(outcome) => failures.push(format!("{name}: expected {expected}, got {outcome}")),
            Err(err) => failures.push(format!("{name}: {err}")),
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases failed:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

fn check_moves(context: &TestContext<UnitMode>, section: &str) {
    let program = compile(CHESS_SOURCE);
    let cases: Vec<MoveCase> = move_cases().into_iter().filter(|c| c.section == section).collect();
    check_all(context, &program, &cases, |case| {
        let witness = ChessWitness::new(&program)
            .expect("program should expose its declared witness types")
            .set("INITIAL_STATE", case.state.clone())
            .set("MOVES", moves(case.steps.clone()))
            .with_budget_padding();
        (&case.name, case.legal, witness)
    });
}

fn check_claims(context: &TestContext<UnitMode>, section: &str) {
    let program = compile(CHESS_STALEMATE_SOURCE);
    let cases: Vec<ClaimCase> = claim_cases().into_iter().filter(|c| c.section == section).collect();
    check_all(context, &program, &cases, |case| {
        let witness = ChessWitness::new(&program)
            .expect("program should expose its declared witness types")
            .set("BOARD", case.board.clone())
            .set("SIDE_TO_MOVE", format!("Color::{}", case.side_to_move))
            .with_budget_padding();
        (&case.name, case.valid, witness)
    });
}

#[simplex::unit]
fn every_section_has_a_test(_context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let mut moves: Vec<String> = move_cases().into_iter().map(|c| c.section).collect();
    moves.dedup();
    assert_eq!(moves, MOVE_SECTIONS, "fixtures/moves.txt sections");
    let mut claims: Vec<String> = claim_cases().into_iter().map(|c| c.section).collect();
    claims.dedup();
    assert_eq!(claims, CLAIM_SECTIONS, "fixtures/stalemate.txt sections");
    Ok(())
}

#[simplex::unit]
fn pieces(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    check_moves(&context, "pieces");
    Ok(())
}

#[simplex::unit]
fn pawns(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    check_moves(&context, "pawns");
    Ok(())
}

#[simplex::unit]
fn promotion(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    check_moves(&context, "promotion");
    Ok(())
}

#[simplex::unit]
fn en_passant(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    check_moves(&context, "en_passant");
    Ok(())
}

#[simplex::unit]
fn castling(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    check_moves(&context, "castling");
    Ok(())
}

#[simplex::unit]
fn king_safety(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    check_moves(&context, "king_safety");
    Ok(())
}

#[simplex::unit]
fn sequences(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    check_moves(&context, "sequences");
    Ok(())
}

#[simplex::unit]
fn claims(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    check_claims(&context, "claims");
    Ok(())
}
