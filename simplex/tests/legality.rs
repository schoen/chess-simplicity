//! Integration tests for chess.simf's move-sequence entry point: a
//! `GameState` plus a `List<Move, 8>`, folded through `apply_move_step`. A
//! legal sequence should be accepted; in an illegal one, the program should
//! reject the spend.

use chess_simplex::board_literal::*;
use chess_simplex::cost;
use chess_simplex::programs::{CHESS_SOURCE, CHESS_UNPADDED_SOURCE, expect_accepted, expect_rejected, load_program};
use chess_simplex::witness::ChessWitness;

fn expect_legal(context: &simplex::elements::TestContext, witness: ChessWitness) {
    cost::record(CHESS_SOURCE, CHESS_UNPADDED_SOURCE, &witness);
    expect_accepted(context, &load_program(context, CHESS_SOURCE), witness);
}

fn expect_illegal(context: &simplex::elements::TestContext, witness: ChessWitness) {
    cost::record(CHESS_SOURCE, CHESS_UNPADDED_SOURCE, &witness);
    expect_rejected(context, &load_program(context, CHESS_SOURCE), witness);
}

fn witness_for(context: &simplex::elements::TestContext, state: String, steps: Vec<String>) -> ChessWitness {
    ChessWitness::new(&load_program(context, CHESS_SOURCE))
        .expect("program should expose its declared witness types")
        .set("INITIAL_STATE", state)
        .set("MOVES", moves(steps))
        .with_budget_padding()
}

#[simplex::test]
fn legal_opening_pawn_push(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let state = game_state(&starting_board(), "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((1, 4), (3, 4), None)]); // e2-e4
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_knight_shaped_pawn_move(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let state = game_state(&starting_board(), "White", FULL_RIGHTS, None, 0);
    // e2 can't reach e5 in one move.
    let witness = witness_for(&context, state, vec![mv((1, 4), (4, 4), None)]);
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_moving_into_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // White king e1, blocking pawn e4, black rook e8: the pawn is pinned.
    // Capturing the knight on d5 would be an ordinary pawn capture (see
    // `legal_pawn_capturing_diagonally`), but it takes the pawn off the
    // e-file and exposes the king to the rook.
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((3, 4), "White", "Pawn"),   // e4
        ((4, 3), "Black", "Knight"), // d5
        ((7, 4), "Black", "Rook"),   // e8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((3, 4), (4, 3), None)]); // exd5
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_short_opening_sequence(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let state = game_state(&starting_board(), "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((1, 4), (3, 4), None), // e2-e4
            mv((6, 4), (4, 4), None), // e7-e5
            mv((0, 1), (2, 2), None), // Nb1-c3
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_second_move_in_sequence(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let state = game_state(&starting_board(), "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((1, 4), (3, 4), None), // e2-e4: legal
            mv((1, 3), (3, 3), None), // d2-d4: illegal -- it's Black's turn
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_castle_kingside(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((0, 0), "White", "Rook"),
        ((0, 7), "White", "Rook"),
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 4), (0, 6), None)]); // O-O
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_castle_through_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((0, 0), "White", "Rook"),
        ((0, 7), "White", "Rook"),
        ((7, 4), "Black", "King"),
        ((7, 5), "Black", "Rook"), // controls f1, the king's passed-through square
    ]);
    let state = game_state(&board, "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 4), (0, 6), None)]); // O-O
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_en_passant_capture(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((4, 4), "White", "Pawn"), // e5
        ((4, 3), "Black", "Pawn"), // d5, just double-pushed
        ((0, 4), "White", "King"),
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, Some((5, 3)), 0); // d6
    let witness = witness_for(&context, state, vec![mv((4, 4), (5, 3), None)]); // exd6 e.p.
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_promotion(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((6, 4), "White", "Pawn"), // e7
        ((0, 4), "White", "King"),
        ((7, 0), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((6, 4), (7, 4), Some("Queen"))]);
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_promotion_missing_choice(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((6, 4), "White", "Pawn"),
        ((0, 4), "White", "King"),
        ((7, 0), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((6, 4), (7, 4), None)]); // no promotion piece chosen
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_wrong_side_to_move(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // It's White's turn, but the only piece on b1 is Black's -- rejected
    // before anything needs a king on the board at all.
    let board = custom_board(&[((0, 1), "Black", "Knight")]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 1), (2, 2), None)]);
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_capturing_own_piece(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 0), "White", "Rook"),
        ((0, 5), "White", "Pawn"),
        ((7, 4), "White", "King"), // out of the way, on rank 8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 0), (0, 5), None)]);
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_capturing_to_an_empty_square_on_the_same_rank(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 0), "White", "Rook"),
        ((0, 5), "White", "Pawn"),
        ((7, 4), "White", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 0), (0, 4), None)]);
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_no_piece_on_source_square(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[((7, 4), "White", "King")]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((3, 3), (4, 4), None)]);
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_out_of_range_coordinates(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // (15, 15) is off the board -- must be rejected before anything else
    // runs. See chess.simf's `is_valid_coord` doc comment for why this
    // check exists at all: an out-of-range `Coord` can alias or silently
    // vanish a piece if it ever reaches get_square/set_square unchecked.
    let board = custom_board(&[((0, 0), "White", "Rook"), ((7, 4), "White", "King")]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 0), (15, 15), None)]);
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_promotion_field_on_non_promotion_move(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 0), "White", "Rook"),
        ((0, 5), "White", "Pawn"),
        ((7, 4), "White", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    // A promotion field on an ordinary rook move (not even a pawn move) is rejected.
    let witness = witness_for(&context, state, vec![mv((0, 0), (0, 4), Some("Queen"))]);
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_en_passant_without_recorded_target(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((4, 4), "White", "Pawn"), // e5
        ((4, 3), "Black", "Pawn"), // d5
        ((0, 4), "White", "King"),
        ((7, 4), "Black", "King"),
    ]);
    // Same shape as `legal_en_passant_capture`, but with no en passant
    // target recorded in the state -- the window has already closed (or
    // never really opened).
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((4, 4), (5, 3), None)]);
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_castle_without_rights(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((0, 0), "White", "Rook"),
        ((0, 7), "White", "Rook"),
        ((7, 4), "Black", "King"),
    ]);
    // Position is otherwise perfect for castling, but the right has already been lost.
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 4), (0, 6), None)]);
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_promotion_to_king(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((6, 4), "White", "Pawn"),
        ((0, 4), "White", "King"),
        ((7, 0), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((6, 4), (7, 4), Some("King"))]);
    expect_illegal(&context, witness);
    Ok(())
}

// ---------------------------------------------------------------------------
// Attack-pattern coverage. The witness-driven entry point reaches
// `is_square_attacked` (and the piece-specific helpers it dispatches to)
// only through move legality, so these tests express attack patterns as
// move-legality outcomes ("does moving here leave or put my king in
// check?").
// ---------------------------------------------------------------------------

#[simplex::test]
fn illegal_king_moving_into_knight_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Black knight on c8 attacks a7/b6/d6/g7 -- not b7 itself. White king on
    // b7 is safe where it stands, but a7 is in the knight's attack set.
    let board = custom_board(&[
        ((6, 1), "White", "King"),  // b7
        ((7, 2), "Black", "Knight"), // c8
        ((0, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((6, 1), (6, 0), None)]); // Kb7-a7
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_king_moving_into_pawn_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Black pawn on e5 attacks d4/f4 diagonally, not e4 straight ahead.
    // White king on e4 is safe; d4 is not.
    let board = custom_board(&[
        ((3, 4), "White", "King"), // e4
        ((4, 4), "Black", "Pawn"), // e5
        ((0, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((3, 4), (3, 3), None)]); // Ke4-d4
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_king_capturing_pawn_head_on(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Same board as above, but the king captures the pawn straight ahead
    // instead -- legal, since a pawn does not attack the square directly in
    // front of it (only its two diagonals). Demonstrates the same rule from
    // the opposite, legal side.
    let board = custom_board(&[
        ((3, 4), "White", "King"), // e4
        ((4, 4), "Black", "Pawn"), // e5
        ((0, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((3, 4), (4, 4), None)]); // Kxe5
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_king_moving_into_bishop_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Black bishop on a8 controls the a8-h1 diagonal (b7, c6, ...), not the
    // a-file. White king on a7 is safe; b7 is not.
    let board = custom_board(&[
        ((6, 0), "White", "King"),  // a7
        ((7, 0), "Black", "Bishop"), // a8
        ((0, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((6, 0), (6, 1), None)]); // Ka7-b7
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_king_moving_into_queen_check_along_file(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Black queen on e8 controls the whole e-file, among other lines. White
    // king on d6 is off that file and safe; e6 is on it.
    let board = custom_board(&[
        ((5, 3), "White", "King"), // d6
        ((7, 4), "Black", "Queen"), // e8
        ((0, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((5, 3), (5, 4), None)]); // Kd6-e6
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_king_moving_behind_blocked_rook_attack(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Black rook on a1 controls the a-file, but a white pawn on a4 blocks
    // the ray -- a5/a6/a7/a8 are all out of the rook's reach. White king on
    // b7 can safely step to a7, even though it's nominally on the rook's
    // file, because the pawn shadows it. Mirrors chess.simf's own
    // is_square_attacked unit test for the same blocking behavior.
    let board = custom_board(&[
        ((6, 1), "White", "King"), // b7
        ((0, 0), "Black", "Rook"), // a1
        ((3, 0), "White", "Pawn"), // a4, blocks the rook's ray
        ((0, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((6, 1), (6, 0), None)]); // Kb7-a7
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_black_king_moving_into_white_bishop_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Color-symmetry check: every attack-pattern test so far has Black
    // doing the attacking and White moving. Same a8-h1 diagonal as
    // `illegal_king_moving_into_bishop_check`, but with the colors
    // swapped and Black to move -- makes sure the attacker-color logic
    // isn't silently asymmetric.
    let board = custom_board(&[
        ((6, 0), "Black", "King"),  // a7
        ((7, 0), "White", "Bishop"), // a8
        ((7, 7), "White", "King"),  // h8
    ]);
    let state = game_state(&board, "Black", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((6, 0), (6, 1), None)]); // Ka7-b7
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_full_open_rank_rook_slide(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // A long, completely unobstructed slide the full width of the board
    // (a1-h1) -- distinct from the shorter slides in other tests, and
    // from the blocked-ray tests, which only ever check 2-3 squares.
    let board = custom_board(&[
        ((0, 0), "White", "Rook"), // a1
        ((7, 7), "White", "King"), // h8
        ((7, 0), "Black", "King"), // a8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 0), (0, 7), None)]); // Ra1-h1
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_ignoring_check_with_an_unrelated_move(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The "must address check" rule: White's king is in check from a
    // rook on the a-file, and White tries to push an unrelated pawn
    // instead of blocking, capturing, or moving the king -- illegal,
    // since the king is still in check afterward.
    let board = custom_board(&[
        ((0, 0), "White", "King"),
        ((0, 1), "White", "Pawn"), // b1, nothing to do with the check
        ((7, 0), "Black", "Rook"), // a8, checks along the a-file
        ((7, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 1), (1, 1), None)]); // b1-b2
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_king_escapes_check_to_safe_square(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Same check as above, but the king itself steps sideways, off the
    // a-file entirely, to a square the rook doesn't control -- legal.
    let board = custom_board(&[
        ((0, 0), "White", "King"),
        ((7, 0), "Black", "Rook"), // a8, checks along the a-file
        ((7, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 0), (0, 1), None)]); // Ka1-b1
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_underpromotion_to_knight(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Promotion isn't required to be to a queen -- underpromoting to a
    // knight (the classic "avoid stalemate" / "fork" reason to do this
    // in real games) is just as legal.
    let board = custom_board(&[
        ((0, 0), "White", "King"),
        ((6, 4), "White", "Pawn"), // e7
        ((7, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((6, 4), (7, 4), Some("Knight"))]);
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_promotion_to_pawn(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // `illegal_promotion_to_king` already covers one invalid promotion
    // target; a pawn is the other obviously-invalid one (can't promote
    // to what you already are).
    let board = custom_board(&[
        ((0, 0), "White", "King"),
        ((6, 4), "White", "Pawn"),
        ((7, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((6, 4), (7, 4), Some("Pawn"))]);
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_king_moving_adjacent_to_enemy_king(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Kings can never be adjacent to each other (each attacks all 8 of its
    // own neighbors, including the other king's would-be destination).
    // White king a1 is safe; b2 is not, since black's king sits on b3.
    let board = custom_board(&[
        ((0, 0), "White", "King"), // a1
        ((2, 1), "Black", "King"), // b3
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 0), (1, 1), None)]); // Ka1-b2
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_king_moving_into_corner_to_corner_diagonal_attack(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // A bishop on a1 controls the entire a1-h8 diagonal, unobstructed, all
    // the way to the far corner. White king on h7 is safe (off the
    // diagonal); h8 is not.
    let board = custom_board(&[
        ((6, 7), "White", "King"),  // h7
        ((0, 0), "Black", "Bishop"), // a1
        ((7, 0), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((6, 7), (7, 7), None)]); // Kh7-h8
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_king_moving_behind_blocked_bishop_attack(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Same a1-h8 diagonal, but a white pawn on c3 blocks it -- everything
    // beyond c3 (d4 through h8) is shielded. King can safely step to h8.
    let board = custom_board(&[
        ((6, 6), "White", "King"),  // g7
        ((0, 0), "Black", "Bishop"), // a1
        ((2, 2), "White", "Pawn"),  // c3, blocks the diagonal
        ((0, 7), "Black", "King"),  // h1, well clear of h8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((6, 6), (7, 7), None)]); // Kg7-h8
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_castle_queenside_through_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Mirrors `illegal_castle_through_check`, but queenside: a black rook
    // on d8 controls d1, the square the king passes through on the way to
    // c1.
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((0, 0), "White", "Rook"),
        ((0, 7), "White", "Rook"),
        ((7, 3), "Black", "Rook"), // d8, controls d1
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 4), (0, 2), None)]); // O-O-O
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_castle_after_rook_moves_away(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The h1 rook steps away and comes back, which permanently clears
    // White's kingside right, so castling afterward is illegal even though
    // the position matches the start. `legal_castle_kingside_after_waiting_moves`
    // is the same sequence with the knight moving instead of the rook.
    let board = custom_board(&[
        ((0, 1), "White", "Knight"), // b1
        ((0, 4), "White", "King"),   // e1
        ((0, 7), "White", "Rook"),   // h1
        ((7, 4), "Black", "King"),   // e8
    ]);
    let state = game_state(&board, "White", (true, false, false, false), None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 7), (1, 7), None), // Rh1-h2
            mv((7, 4), (7, 3), None), // Ke8-d8
            mv((1, 7), (0, 7), None), // Rh2-h1
            mv((7, 3), (7, 4), None), // Kd8-e8
            mv((0, 4), (0, 6), None), // O-O
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_fools_mate_all_moves(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The shortest possible complete game of chess: 1.f3 e5 2.g4 Qh4# --
    // four half-moves, the last one delivering checkmate. This only proves
    // each half-move is individually legal per `is_legal_move`, the same
    // thing every other test here proves. Checkmate itself is never checked
    // on chain: the mated player can't move, so the move deadline ends the
    // game (see notes/covenant-design.md).
    let state = game_state(&starting_board(), "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((1, 5), (2, 5), None), // f2-f3
            mv((6, 4), (4, 4), None), // e7-e5
            mv((1, 6), (3, 6), None), // g2-g4
            mv((7, 3), (3, 7), None), // Qd8-h4#
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_checkmating_rook_move_from_endgame_position(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // A classic back-rank mate, starting directly from a constructed
    // endgame position (not derived from an opening) rather than a full
    // game: black's king is boxed in on g8 by its own pawns on f7/g7/h7,
    // and White's rook slides the length of the open e-file to deliver
    // mate on e8. As with the Fool's Mate test above, this only proves the
    // rook's move is legal; checkmate itself is never checked on chain.
    let board = custom_board(&[
        ((0, 0), "White", "King"),
        ((0, 4), "White", "Rook"), // e1
        ((6, 5), "Black", "Pawn"), // f7
        ((6, 6), "Black", "Pawn"), // g7
        ((6, 7), "Black", "Pawn"), // h7
        ((7, 6), "Black", "King"), // g8, boxed in by its own pawns
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 4), (7, 4), None)]); // Re1-e8#
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_knight_jumps_over_pieces(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Unlike every sliding piece, a knight ignores anything in its way --
    // b1 is surrounded by White's own pawns and king, but Nb1-c3 is still
    // a perfectly ordinary legal move.
    let board = custom_board(&[
        ((0, 0), "White", "King"),
        ((0, 1), "White", "Knight"), // b1
        ((0, 2), "White", "Pawn"),
        ((0, 3), "White", "Pawn"),
        ((1, 0), "White", "Pawn"),
        ((1, 1), "White", "Pawn"),
        ((7, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 1), (2, 2), None)]); // Nb1-c3
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_pawn_double_push_from_non_starting_rank(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // A two-square pawn advance is only ever legal from a pawn's own
    // starting rank -- a pawn already on e3 can't jump to e5.
    let board = custom_board(&[
        ((0, 0), "White", "King"),
        ((2, 4), "White", "Pawn"), // e3
        ((7, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((2, 4), (4, 4), None)]);
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_castle_while_in_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Distinct from `illegal_castle_through_check` (which is about the
    // square the king passes *through*): here the king is already in
    // check *before* castling even starts, which is illegal regardless
    // of whether the destination and passed-through squares are safe.
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((0, 7), "White", "Rook"),
        ((7, 4), "Black", "Rook"), // e8, checks straight down the e-file
        ((7, 0), "Black", "King"),
    ]);
    let state = game_state(&board, "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 4), (0, 6), None)]); // O-O
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_castle_when_rook_missing_despite_rights(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // `illegal_castle_without_rights` covers the rights flag being false;
    // this covers the flag being (unrealistically) true while the rook
    // itself just isn't on its home square -- `can_castle` has to check
    // the actual board, not just the rights bookkeeping.
    let board = custom_board(&[((0, 4), "White", "King"), ((7, 7), "Black", "King")]);
    let state = game_state(&board, "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 4), (0, 6), None)]); // O-O
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_discovered_self_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // A knight on e2 blocks a black rook's attack down the e-file onto
    // White's own king on e1. Moving the knight away (to a square that's
    // itself perfectly safe) is still illegal, because it exposes the
    // king to the now-unblocked rook -- a discovered self-check, distinct
    // from `illegal_moving_into_check`'s pin (where the pinned piece
    // itself moves off the line; here a *different* piece moves away
    // from in front of the attacker).
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((1, 4), "White", "Knight"), // e2, blocking
        ((7, 4), "Black", "Rook"),   // e8
        ((7, 7), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((1, 4), (2, 2), None)]); // Ne2-c3
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_en_passant_to_wrong_target_square(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The recorded en passant target is d6, from Black's d-pawn double
    // push. White's e-pawn tries to capture "en passant" onto f6 instead,
    // behind the black pawn on f5. That pawn didn't just double-push and
    // f6 is empty, so the move is neither en passant nor an ordinary
    // capture.
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((4, 3), "Black", "Pawn"), // d5, just double-pushed
        ((4, 4), "White", "Pawn"), // e5
        ((4, 5), "Black", "Pawn"), // f5, NOT the pawn that just moved
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, Some((5, 3)), 0); // d6
    let witness = witness_for(&context, state, vec![mv((4, 4), (5, 5), None)]); // exf6, not a legal en passant
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_stalemate_claim_refutation(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Two lone kings, far apart: black's king (a8) has three completely
    // open neighbors. `is_valid_stalemate_claim`'s cheap precondition (not
    // in check) is met here too -- see `stalemate.rs` -- but a7 is a real
    // legal move for Black, so this move disproves the claim. This is
    // exactly `refutes_stalemate_claim`, which is just `is_legal_move`
    // under a different name (see the comment on that function).
    let board = custom_board(&[((7, 0), "Black", "King"), ((0, 7), "White", "King")]);
    let state = game_state(&board, "Black", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((7, 0), (6, 0), None)]); // Ka8-a7
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_pawn_capturing_diagonally(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // `illegal_moving_into_check` without the pinning rook: an ordinary
    // diagonal pawn capture.
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((3, 4), "White", "Pawn"),   // e4
        ((4, 3), "Black", "Knight"), // d5
        ((7, 0), "Black", "King"),   // a8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((3, 4), (4, 3), None)]); // exd5
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_pawn_moving_diagonally_to_empty_square(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // `legal_pawn_capturing_diagonally` without the knight: a pawn moves
    // diagonally only to capture.
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((3, 4), "White", "Pawn"), // e4
        ((7, 0), "Black", "King"), // a8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((3, 4), (4, 3), None)]); // e4-d5
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_pinned_pawn_pushing_along_the_pin_line(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The board from `illegal_moving_into_check`: the pinned pawn can still
    // advance, because it stays between the rook and the king.
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((3, 4), "White", "Pawn"),   // e4
        ((4, 3), "Black", "Knight"), // d5
        ((7, 4), "Black", "Rook"),   // e8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((3, 4), (4, 4), None)]); // e4-e5
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_pinned_rook_capturing_the_pinner(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // A rook pinned on the e-file can move along it, including capturing
    // the piece that pins it.
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((3, 4), "White", "Rook"), // e4
        ((7, 4), "Black", "Rook"), // e8
        ((7, 0), "Black", "King"), // a8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((3, 4), (7, 4), None)]); // Rxe8
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_pinned_rook_moving_off_the_pin_line(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Same board as `legal_pinned_rook_capturing_the_pinner`: leaving the
    // e-file exposes the king.
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((3, 4), "White", "Rook"), // e4
        ((7, 4), "Black", "Rook"), // e8
        ((7, 0), "Black", "King"), // a8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((3, 4), (3, 3), None)]); // Re4-d4
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_pawn_single_push(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 0), "White", "King"), // a1
        ((3, 4), "White", "Pawn"), // e4
        ((7, 7), "Black", "King"), // h8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((3, 4), (4, 4), None)]); // e4-e5
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_pawn_pushing_into_occupied_square(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // `legal_pawn_single_push` with a black pawn on e5: a pawn can't push
    // into, or capture straight ahead onto, an occupied square.
    let board = custom_board(&[
        ((0, 0), "White", "King"), // a1
        ((3, 4), "White", "Pawn"), // e4
        ((4, 4), "Black", "Pawn"), // e5
        ((7, 7), "Black", "King"), // h8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((3, 4), (4, 4), None)]); // e4-e5
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_pawn_double_push(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 0), "White", "King"), // a1
        ((1, 4), "White", "Pawn"), // e2
        ((7, 7), "Black", "King"), // h8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((1, 4), (3, 4), None)]); // e2-e4
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_pawn_double_push_through_occupied_square(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // `legal_pawn_double_push` with a black knight on e3: the landing square
    // is empty, but the pawn can't pass through the knight.
    let board = custom_board(&[
        ((0, 0), "White", "King"),   // a1
        ((1, 4), "White", "Pawn"),   // e2
        ((2, 4), "Black", "Knight"), // e3
        ((7, 7), "Black", "King"),   // h8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((1, 4), (3, 4), None)]); // e2-e4
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_black_promotion(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Every other promotion test is White's: Black promotes on rank 1.
    let board = custom_board(&[
        ((1, 4), "Black", "Pawn"), // e2
        ((7, 0), "White", "King"), // a8
        ((7, 7), "Black", "King"), // h8
    ]);
    let state = game_state(&board, "Black", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((1, 4), (0, 4), Some("Queen"))]); // e1=Q
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_black_pawn_reaching_last_rank_without_promoting(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // `legal_black_promotion` without a promotion piece.
    let board = custom_board(&[
        ((1, 4), "Black", "Pawn"), // e2
        ((7, 0), "White", "King"), // a8
        ((7, 7), "Black", "King"), // h8
    ]);
    let state = game_state(&board, "Black", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((1, 4), (0, 4), None)]); // e1
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_castle_queenside(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The board from `legal_castle_kingside`, castling the other way.
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((0, 0), "White", "Rook"),
        ((0, 7), "White", "Rook"),
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 4), (0, 2), None)]); // O-O-O
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_castle_kingside_through_own_piece(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The board from `legal_castle_kingside` with a white knight on g1,
    // between the king and the rook.
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((0, 0), "White", "Rook"),
        ((0, 6), "White", "Knight"), // g1
        ((0, 7), "White", "Rook"),
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 4), (0, 6), None)]); // O-O
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_castle_queenside_with_b_file_occupied(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The board from `legal_castle_queenside` with a white knight on b1.
    // The king never crosses b1, so b1 may be attacked, but it must be empty.
    let board = custom_board(&[
        ((0, 4), "White", "King"),
        ((0, 0), "White", "Rook"),
        ((0, 1), "White", "Knight"), // b1
        ((0, 7), "White", "Rook"),
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 4), (0, 2), None)]); // O-O-O
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_castle_kingside_after_waiting_moves(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Control for `illegal_castle_after_rook_moves_away` and
    // `illegal_castle_after_king_moves_away`: the same sequence with the
    // knight moving out and back instead, which leaves the right intact.
    let board = custom_board(&[
        ((0, 1), "White", "Knight"), // b1
        ((0, 4), "White", "King"),   // e1
        ((0, 7), "White", "Rook"),   // h1
        ((7, 4), "Black", "King"),   // e8
    ]);
    let state = game_state(&board, "White", (true, false, false, false), None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 1), (2, 2), None), // Nb1-c3
            mv((7, 4), (7, 3), None), // Ke8-d8
            mv((2, 2), (0, 1), None), // Nc3-b1
            mv((7, 3), (7, 4), None), // Kd8-e8
            mv((0, 4), (0, 6), None), // O-O
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_castle_after_king_moves_away(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The king steps away and comes back, which permanently clears both of
    // White's castling rights.
    let board = custom_board(&[
        ((0, 1), "White", "Knight"), // b1
        ((0, 4), "White", "King"),   // e1
        ((0, 7), "White", "Rook"),   // h1
        ((7, 4), "Black", "King"),   // e8
    ]);
    let state = game_state(&board, "White", (true, false, false, false), None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 4), (1, 4), None), // Ke1-e2
            mv((7, 4), (7, 3), None), // Ke8-d8
            mv((1, 4), (0, 4), None), // Ke2-e1
            mv((7, 3), (7, 4), None), // Kd8-e8
            mv((0, 4), (0, 6), None), // O-O
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_castle_kingside_after_bishop_and_rook_moves(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Control for illegal_castle_with_visiting_rook_after_capture: the same
    // position, with none of the moves touching h1.
    let board = custom_board(&[
        ((0, 4), "White", "King"),   // e1
        ((0, 7), "White", "Rook"),   // h1
        ((1, 7), "White", "Rook"),   // h2
        ((5, 2), "Black", "Bishop"), // c6
        ((7, 4), "Black", "King"),   // e8
    ]);
    let state = game_state(&board, "Black", (true, false, false, false), None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((5, 2), (4, 3), None), // Bc6-d5
            mv((1, 7), (2, 7), None), // Rh2-h3
            mv((7, 4), (7, 3), None), // Ke8-d8
            mv((0, 4), (0, 6), None), // O-O
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_castle_with_visiting_rook_after_capture(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Black captures the h1 rook on its home square, and White's other rook
    // takes its place. A rook is on h1 again, but the kingside right was
    // lost with the capture.
    let board = custom_board(&[
        ((0, 4), "White", "King"),   // e1
        ((0, 7), "White", "Rook"),   // h1
        ((1, 7), "White", "Rook"),   // h2
        ((5, 2), "Black", "Bishop"), // c6
        ((7, 4), "Black", "King"),   // e8
    ]);
    let state = game_state(&board, "Black", (true, false, false, false), None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((5, 2), (0, 7), None), // Bxh1
            mv((1, 7), (0, 7), None), // Rh2xh1
            mv((7, 4), (7, 3), None), // Ke8-d8
            mv((0, 4), (0, 6), None), // O-O
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_rook_moving_along_open_file(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 0), "White", "Rook"), // a1
        ((0, 4), "White", "King"),
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 0), (2, 0), None)]); // Ra1-a3
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_rook_moving_through_a_piece(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // `legal_rook_moving_along_open_file` with a white pawn on a2.
    let board = custom_board(&[
        ((0, 0), "White", "Rook"), // a1
        ((1, 0), "White", "Pawn"), // a2
        ((0, 4), "White", "King"),
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 0), (2, 0), None)]); // Ra1-a3
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_bishop_moving_along_open_diagonal(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 2), "White", "Bishop"), // c1
        ((0, 4), "White", "King"),
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 2), (2, 4), None)]); // Bc1-e3
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_bishop_moving_through_a_piece(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // `legal_bishop_moving_along_open_diagonal` with a white pawn on d2.
    let board = custom_board(&[
        ((0, 2), "White", "Bishop"), // c1
        ((1, 3), "White", "Pawn"),   // d2
        ((0, 4), "White", "King"),
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 2), (2, 4), None)]); // Bc1-e3
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_queen_capturing_the_blocking_piece(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 3), "White", "Queen"),  // d1
        ((3, 3), "Black", "Knight"), // d4
        ((0, 4), "White", "King"),
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 3), (3, 3), None)]); // Qxd4
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_queen_moving_through_an_enemy_piece(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The board from `legal_queen_capturing_the_blocking_piece`: the queen
    // can capture the knight but can't pass it.
    let board = custom_board(&[
        ((0, 3), "White", "Queen"),  // d1
        ((3, 3), "Black", "Knight"), // d4
        ((0, 4), "White", "King"),
        ((7, 4), "Black", "King"),
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(&context, state, vec![mv((0, 3), (5, 3), None)]); // Qd1-d6
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_seven_move_worst_case_for_budget(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // A full `List<Move, 8>` (which holds at most 7 moves) of the most
    // expensive kinds of move: both sides castle, an en passant capture, a
    // promotion for each color, and a capture.
    // Budget padding has to cover this, not just the shorter tests.
    let board = custom_board(&[
        ((0, 0), "White", "Rook"), // a1
        ((0, 4), "White", "King"), // e1
        ((0, 7), "White", "Rook"), // h1
        ((1, 1), "Black", "Pawn"), // b2
        ((1, 5), "White", "Pawn"), // f2, keeps the f1 rook off f8 after O-O
        ((4, 4), "White", "Pawn"), // e5
        ((6, 1), "White", "Pawn"), // b7
        ((6, 3), "Black", "Pawn"), // d7
        ((7, 0), "Black", "Rook"), // a8
        ((7, 4), "Black", "King"), // e8
        ((7, 7), "Black", "Rook"), // h8
    ]);
    let state = game_state(&board, "White", FULL_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 4), (0, 6), None),          // O-O
            mv((6, 3), (4, 3), None),          // d7-d5
            mv((4, 4), (5, 3), None),          // exd6 e.p.
            mv((7, 4), (7, 6), None),          // O-O
            mv((6, 1), (7, 1), Some("Queen")), // b8=Q
            mv((1, 1), (0, 1), Some("Queen")), // b1=Q
            mv((0, 0), (0, 1), None),          // Raxb1
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}


#[simplex::test]
fn illegal_en_passant_exposing_king_along_rank(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The White king, both pawns and a Black rook share the 5th rank. Capturing
    // en passant removes both pawns from it at once, exposing the king to the
    // rook, although neither pawn is pinned on its own.
    let board = custom_board(&[
        ((4, 0), "White", "King"), // a5
        ((4, 4), "White", "Pawn"), // e5
        ((4, 3), "Black", "Pawn"), // d5
        ((4, 7), "Black", "Rook"), // h5
        ((7, 4), "Black", "King"), // e8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, Some((5, 3)), 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((4, 4), (5, 3), None), // exd6 e.p.
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_pawn_push_beside_en_passant_pin(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Control for illegal_en_passant_exposing_king_along_rank: the same
    // position, but the pawn pushes instead, leaving the d5 pawn to block the
    // rook.
    let board = custom_board(&[
        ((4, 0), "White", "King"), // a5
        ((4, 4), "White", "Pawn"), // e5
        ((4, 3), "Black", "Pawn"), // d5
        ((4, 7), "Black", "Rook"), // h5
        ((7, 4), "Black", "King"), // e8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, Some((5, 3)), 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((4, 4), (5, 4), None), // e5-e6
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_en_passant_capturing_the_checking_pawn(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Black's double push gives check, and capturing that pawn en passant is
    // the answer: it removes the checking piece.
    let board = custom_board(&[
        ((3, 4), "White", "King"), // e4
        ((4, 4), "White", "Pawn"), // e5
        ((6, 3), "Black", "Pawn"), // d7
        ((7, 7), "Black", "King"), // h8
    ]);
    let state = game_state(&board, "Black", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((6, 3), (4, 3), None), // d7-d5+
            mv((4, 4), (5, 3), None), // exd6 e.p.
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_en_passant_right_after_double_push(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Control for illegal_en_passant_after_the_right_expires: the capture
    // comes immediately after the double push.
    let board = custom_board(&[
        ((0, 4), "White", "King"), // e1
        ((4, 4), "White", "Pawn"), // e5
        ((6, 3), "Black", "Pawn"), // d7
        ((7, 4), "Black", "King"), // e8
    ]);
    let state = game_state(&board, "Black", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((6, 3), (4, 3), None), // d7-d5
            mv((4, 4), (5, 3), None), // exd6 e.p.
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_en_passant_after_the_right_expires(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // En passant is allowed only on the move right after the double push.
    // Here White waits a move, so the capture comes too late.
    let board = custom_board(&[
        ((0, 4), "White", "King"), // e1
        ((4, 4), "White", "Pawn"), // e5
        ((6, 3), "Black", "Pawn"), // d7
        ((7, 4), "Black", "King"), // e8
    ]);
    let state = game_state(&board, "Black", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((6, 3), (4, 3), None), // d7-d5
            mv((0, 4), (1, 4), None), // Ke1-e2
            mv((7, 4), (7, 3), None), // Ke8-d8
            mv((4, 4), (5, 3), None), // exd6 e.p.
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_capturing_one_checker_in_double_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The rook on e8 and the knight on d3 both give check. Capturing the
    // knight leaves the rook's check in place, so only a king move can answer
    // a double check.
    let board = custom_board(&[
        ((0, 4), "White", "King"),   // e1
        ((0, 5), "White", "Bishop"), // f1
        ((2, 3), "Black", "Knight"), // d3
        ((7, 4), "Black", "Rook"),   // e8
        ((7, 0), "Black", "King"),   // a8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 5), (2, 3), None), // Bxd3
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_king_escaping_double_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Control for illegal_capturing_one_checker_in_double_check: the king
    // steps to d2, which neither checking piece attacks.
    let board = custom_board(&[
        ((0, 4), "White", "King"),   // e1
        ((0, 5), "White", "Bishop"), // f1
        ((2, 3), "Black", "Knight"), // d3
        ((7, 4), "Black", "Rook"),   // e8
        ((7, 0), "Black", "King"),   // a8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 4), (1, 3), None), // Ke1-d2
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_king_retreating_along_the_checking_rank(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The rook on a1 checks the king on d1. Stepping to e1 stays on the rook's
    // rank: e1 is shielded only by the king itself, which is no longer on d1
    // once it moves.
    let board = custom_board(&[
        ((0, 3), "White", "King"), // d1
        ((0, 0), "Black", "Rook"), // a1
        ((7, 7), "Black", "King"), // h8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 3), (0, 4), None), // Kd1-e1
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_king_leaving_the_checking_rank(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Control for illegal_king_retreating_along_the_checking_rank: the king
    // steps off the rook's rank.
    let board = custom_board(&[
        ((0, 3), "White", "King"), // d1
        ((0, 0), "Black", "Rook"), // a1
        ((7, 7), "Black", "King"), // h8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 3), (1, 3), None), // Kd1-d2
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_king_capturing_a_protected_pawn(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The pawn on e2 is protected by the knight on f4, so the king can't take
    // it.
    let board = custom_board(&[
        ((0, 4), "White", "King"),   // e1
        ((1, 4), "Black", "Pawn"),   // e2
        ((3, 5), "Black", "Knight"), // f4
        ((7, 7), "Black", "King"),   // h8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 4), (1, 4), None), // Kxe2
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_king_capturing_an_unprotected_pawn(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // Control for illegal_king_capturing_a_protected_pawn: the knight is on
    // f5, where it doesn't protect e2.
    let board = custom_board(&[
        ((0, 4), "White", "King"),   // e1
        ((1, 4), "Black", "Pawn"),   // e2
        ((4, 5), "Black", "Knight"), // f5
        ((7, 7), "Black", "King"),   // h8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 4), (1, 4), None), // Kxe2
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_castle_queenside_with_b1_attacked(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The king passes through d1 and lands on c1, so only e1, d1 and c1 must
    // be safe. The rook crosses b1, but b1 only has to be empty.
    let board = custom_board(&[
        ((0, 0), "White", "Rook"), // a1
        ((0, 4), "White", "King"), // e1
        ((7, 1), "Black", "Rook"), // b8
        ((7, 4), "Black", "King"), // e8
    ]);
    let state = game_state(&board, "White", (false, true, false, false), None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 4), (0, 2), None), // O-O-O
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_castle_kingside_with_the_rook_attacked(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The Black rook on h8 attacks the h1 rook, which doesn't prevent
    // castling.
    let board = custom_board(&[
        ((0, 4), "White", "King"), // e1
        ((0, 7), "White", "Rook"), // h1
        ((7, 0), "Black", "King"), // a8
        ((7, 7), "Black", "Rook"), // h8
    ]);
    let state = game_state(&board, "White", (true, false, false, false), None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 4), (0, 6), None), // O-O
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_black_castle_kingside(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 4), "White", "King"), // e1
        ((7, 4), "Black", "King"), // e8
        ((7, 7), "Black", "Rook"), // h8
    ]);
    let state = game_state(&board, "Black", (false, false, true, false), None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((7, 4), (7, 6), None), // O-O
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_black_castle_queenside(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 4), "White", "King"), // e1
        ((7, 0), "Black", "Rook"), // a8
        ((7, 4), "Black", "King"), // e8
    ]);
    let state = game_state(&board, "Black", (false, false, false, true), None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((7, 4), (7, 2), None), // O-O-O
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_black_castle_through_check(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The White rook on f1 attacks f8, which the Black king would pass
    // through.
    let board = custom_board(&[
        ((0, 4), "White", "King"), // e1
        ((0, 5), "White", "Rook"), // f1
        ((7, 4), "Black", "King"), // e8
        ((7, 7), "Black", "Rook"), // h8
    ]);
    let state = game_state(&board, "Black", (false, false, true, false), None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((7, 4), (7, 6), None), // O-O
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_black_castle_after_rook_moves_away(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // The h8 rook leaves and comes back, which permanently clears Black's
    // kingside right.
    let board = custom_board(&[
        ((0, 4), "White", "King"), // e1
        ((7, 4), "Black", "King"), // e8
        ((7, 7), "Black", "Rook"), // h8
    ]);
    let state = game_state(&board, "Black", (false, false, true, false), None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((7, 7), (6, 7), None), // Rh8-h7
            mv((0, 4), (0, 3), None), // Ke1-d1
            mv((6, 7), (7, 7), None), // Rh7-h8
            mv((0, 3), (0, 4), None), // Kd1-e1
            mv((7, 4), (7, 6), None), // O-O
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_promotion_by_capture(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 4), "White", "King"), // e1
        ((6, 4), "White", "Pawn"), // e7
        ((7, 3), "Black", "Rook"), // d8
        ((7, 7), "Black", "King"), // h8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((6, 4), (7, 3), Some("Queen")), // exd8=Q
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_underpromotion_to_rook(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 4), "White", "King"), // e1
        ((6, 4), "White", "Pawn"), // e7
        ((7, 0), "Black", "King"), // a8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((6, 4), (7, 4), Some("Rook")), // e8=R
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn legal_underpromotion_to_bishop(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 4), "White", "King"), // e1
        ((6, 4), "White", "Pawn"), // e7
        ((7, 0), "Black", "King"), // a8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((6, 4), (7, 4), Some("Bishop")), // e8=B
        ],
    );
    expect_legal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_pawn_moving_backward(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 0), "White", "King"), // a1
        ((3, 4), "White", "Pawn"), // e4
        ((7, 7), "Black", "King"), // h8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((3, 4), (2, 4), None), // e4-e3
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_pawn_capturing_backward(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    let board = custom_board(&[
        ((0, 0), "White", "King"),   // a1
        ((2, 3), "Black", "Knight"), // d3
        ((3, 4), "White", "Pawn"),   // e4
        ((7, 7), "Black", "King"),   // h8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((3, 4), (2, 3), None), // exd3
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_pawn_double_push_onto_occupied_square(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // e3 is empty, but the destination e4 isn't, and a pawn can't capture
    // straight ahead.
    let board = custom_board(&[
        ((0, 4), "White", "King"),   // e1
        ((1, 4), "White", "Pawn"),   // e2
        ((3, 4), "Black", "Knight"), // e4
        ((7, 4), "Black", "King"),   // e8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((1, 4), (3, 4), None), // e2-e4
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}

#[simplex::test]
fn illegal_null_move_by_king(context: simplex::elements::TestContext) -> anyhow::Result<()> {
    // A move must change the board. A king "step" of zero squares would
    // otherwise look like a short king move.
    let board = custom_board(&[
        ((0, 4), "White", "King"), // e1
        ((7, 4), "Black", "King"), // e8
    ]);
    let state = game_state(&board, "White", NO_RIGHTS, None, 0);
    let witness = witness_for(
        &context,
        state,
        vec![
            mv((0, 4), (0, 4), None), // Ke1-e1
        ],
    );
    expect_illegal(&context, witness);
    Ok(())
}
