//! Spends the move-sequence program on a regtest node for a selection of the
//! cases in `fixtures/moves.txt`. `tests/rules.rs` runs every case without a
//! node; these check what only the node checks: that each spend fits its
//! budget, the static memory limit, and the encoding of the pruned program.
//!
//! The selection is the most expensive cases, plus a legal and an illegal
//! case of each kind of move. A legal sequence must be accepted, and in an
//! illegal one the program must reject the spend.

use chess_simplex::fixtures::move_case;
use chess_simplex::programs::{CHESS_SOURCE, expect_accepted, expect_rejected, load_program};

fn spend(context: &simplex::elements::TestContext, name: &str) {
    let case = move_case(name);
    let program = load_program(context, CHESS_SOURCE);
    let witness = case.witness(&program);
    if case.legal {
        expect_accepted(context, &program, witness);
    } else {
        expect_rejected(context, &program, witness);
    }
}

/// One regtest test per named case in `fixtures/moves.txt`.
macro_rules! regtest {
    ($($name:ident),* $(,)?) => {
        $(
            #[simplex::test]
            fn $name(context: simplex::elements::TestContext) -> anyhow::Result<()> {
                spend(&context, stringify!($name));
                Ok(())
            }
        )*
    };
}

regtest! {
    // The most expensive cases.
    legal_seven_move_worst_case_for_budget,
    legal_castle_kingside_after_waiting_moves,
    legal_castle_kingside_after_bishop_and_rook_moves,
    legal_fools_mate_all_moves,
    legal_short_opening_sequence,
    legal_en_passant_capturing_the_checking_pawn,
    legal_en_passant_right_after_double_push,
    // A legal and an illegal case of each kind of move.
    legal_opening_pawn_push,
    illegal_knight_shaped_pawn_move,
    legal_pawn_capturing_diagonally,
    illegal_capturing_own_piece,
    illegal_rook_moving_through_a_piece,
    legal_promotion,
    illegal_promotion_missing_choice,
    legal_castle_queenside,
    illegal_castle_through_check,
    illegal_en_passant_exposing_king_along_rank,
    legal_king_escapes_check_to_safe_square,
    illegal_moving_into_check,
}
