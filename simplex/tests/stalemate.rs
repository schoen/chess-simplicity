//! Integration tests for chess.simf's stalemate-claim entry point
//! (`chess_stalemate.simf`): a bare board plus whose turn it is, asserting
//! `is_valid_stalemate_claim`. This only checks the claim's cheap
//! precondition (the claimant isn't in check) -- it does NOT (and, without
//! full legal-move enumeration, cannot) prove no legal move exists. Whether
//! an eligible claim actually holds up is what the refutation window is
//! for: see `legal_stalemate_claim_refutation` in `legality.rs`, which
//! shows a real move disproving an eligible-but-false claim.

use chess_simplex::board_literal::*;
use chess_simplex::cost;
use chess_simplex::programs::{CHESS_STALEMATE_SOURCE, CHESS_STALEMATE_UNPADDED_SOURCE, expect_accepted, expect_rejected, load_program};
use chess_simplex::witness::ChessWitness;

fn expect_valid_claim(context: &simplex::elements::TestContext, witness: ChessWitness) {
    cost::record(CHESS_STALEMATE_SOURCE, CHESS_STALEMATE_UNPADDED_SOURCE, &witness);
    expect_accepted(context, &load_program(context, CHESS_STALEMATE_SOURCE), witness);
}

fn expect_invalid_claim(context: &simplex::elements::TestContext, witness: ChessWitness) {
    cost::record(CHESS_STALEMATE_SOURCE, CHESS_STALEMATE_UNPADDED_SOURCE, &witness);
    expect_rejected(context, &load_program(context, CHESS_STALEMATE_SOURCE), witness);
}

fn witness_for(context: &simplex::elements::TestContext, board: String, side_to_move: &str) -> ChessWitness {
    ChessWitness::new(&load_program(context, CHESS_STALEMATE_SOURCE))
        .expect("program should expose its declared witness types")
        .set("BOARD", board)
        .set("SIDE_TO_MOVE", format!("Color::{side_to_move}"))
        .with_budget_padding()
}

#[simplex::test]
fn valid_claim_genuine_stalemate(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Black king a8, white king c7, white queen b6: the queen covers a7,
    // b7, and b8 (the black king's only neighbors) without itself
    // attacking a8 -- not in check, and truly no legal reply.
    let board = custom_board(&[
        ((7, 0), "Black", "King"),
        ((6, 2), "White", "King"),
        ((5, 1), "White", "Queen"),
    ]);
    let witness = witness_for(&context, board, "Black");
    expect_valid_claim(&context, witness);
    Ok(())
}

#[simplex::test]
fn valid_claim_precondition_met_but_actually_refutable(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Two lone kings, far apart: the claim's cheap precondition (not in
    // check) is met, so this still broadcasts successfully -- meeting the
    // precondition is not the same as the claim being true. A real
    // refutation move (a7) exists for this exact position; see
    // `legal_stalemate_claim_refutation` in `legality.rs`.
    let board = custom_board(&[((7, 0), "Black", "King"), ((0, 7), "White", "King")]);
    let witness = witness_for(&context, board, "Black");
    expect_valid_claim(&context, witness);
    Ok(())
}

#[simplex::test]
fn invalid_claim_while_in_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Black king a8, white rook a1: direct check along the a-file. Can't
    // claim stalemate while in check -- that would be checkmate, not
    // stalemate.
    let board = custom_board(&[((7, 0), "Black", "King"), ((0, 0), "White", "Rook")]);
    let witness = witness_for(&context, board, "Black");
    expect_invalid_claim(&context, witness);
    Ok(())
}
