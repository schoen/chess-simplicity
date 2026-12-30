//! Small composable builders for SimplicityHL value-syntax strings matching
//! chess.simf's types (`Board`, `GameState`, `Move`, ...). Exists so test
//! files build witness values out of small, named pieces (`starting_board()`,
//! `custom_board(&[...])`, `mv(...)`) instead of hand-typing giant nested
//! literal strings -- the shape of `Board` alone is 8 ranks of 8 squares
//! each, which is unwieldy to write out by hand more than once.

fn sq(piece: Option<(&str, &str)>) -> String {
    match piece {
        None => "None".to_string(),
        Some((color, piece_type)) => format!("Some((Color::{color}, PieceType::{piece_type}))"),
    }
}

fn rank(squares: Vec<String>) -> String {
    assert_eq!(squares.len(), 8, "a Rank has exactly 8 squares");
    format!("[{}]", squares.join(", "))
}

fn board(ranks: Vec<String>) -> String {
    assert_eq!(ranks.len(), 8, "a Board has exactly 8 ranks");
    format!("[{}]", ranks.join(", "))
}

fn empty_rank() -> String {
    rank(vec!["None".to_string(); 8])
}

/// A board with every square empty.
pub fn empty_board() -> String {
    board(vec![empty_rank(); 8])
}

fn back_rank(color: &str) -> String {
    rank(vec![
        sq(Some((color, "Rook"))),
        sq(Some((color, "Knight"))),
        sq(Some((color, "Bishop"))),
        sq(Some((color, "Queen"))),
        sq(Some((color, "King"))),
        sq(Some((color, "Bishop"))),
        sq(Some((color, "Knight"))),
        sq(Some((color, "Rook"))),
    ])
}

fn pawn_rank(color: &str) -> String {
    rank(vec![sq(Some((color, "Pawn"))); 8])
}

/// The standard chess starting position.
pub fn starting_board() -> String {
    board(vec![
        back_rank("White"),
        pawn_rank("White"),
        empty_rank(),
        empty_rank(),
        empty_rank(),
        empty_rank(),
        pawn_rank("Black"),
        back_rank("Black"),
    ])
}

/// A board with only the given pieces placed, everything else empty.
/// Each entry is ((rank, file), color, piece_type), e.g.
/// `((0, 4), "White", "King")` for a white king on e1.
pub fn custom_board(pieces: &[((u8, u8), &str, &str)]) -> String {
    let mut grid: Vec<Vec<String>> = (0..8).map(|_| vec!["None".to_string(); 8]).collect();
    for ((r, f), color, piece_type) in pieces {
        grid[*r as usize][*f as usize] = sq(Some((color, piece_type)));
    }
    board(grid.into_iter().map(rank).collect())
}

fn coord(at: (u8, u8)) -> String {
    format!("({}, {})", at.0, at.1)
}

/// A single `Move` value: `(from, to, promotion)`. `promotion` is a bare
/// `PieceType` variant name (e.g. `"Queen"`) or `None`.
pub fn mv(from: (u8, u8), to: (u8, u8), promotion: Option<&str>) -> String {
    let promo = match promotion {
        None => "None".to_string(),
        Some(piece_type) => format!("Some(PieceType::{piece_type})"),
    };
    format!("({}, {}, {})", coord(from), coord(to), promo)
}

/// A `List<Move, 32>` witness value from a sequence of `mv(...)` strings.
pub fn moves(steps: Vec<String>) -> String {
    format!("list![{}]", steps.join(", "))
}

/// A `GameState` value: `(board, side_to_move, castling_rights, en_passant_target, halfmove_clock)`.
/// `castling_rights` is (white_kingside, white_queenside, black_kingside, black_queenside).
pub fn game_state(
    board: &str,
    side_to_move: &str,
    rights: (bool, bool, bool, bool),
    en_passant_target: Option<(u8, u8)>,
    halfmove_clock: u8,
) -> String {
    let ep = match en_passant_target {
        None => "None".to_string(),
        Some(at) => format!("Some({})", coord(at)),
    };
    format!(
        "({board}, Color::{side_to_move}, ({}, {}, {}, {}), {ep}, {halfmove_clock})",
        rights.0, rights.1, rights.2, rights.3
    )
}

/// `(true, true, true, true)` -- full castling rights for both sides.
pub const FULL_RIGHTS: (bool, bool, bool, bool) = (true, true, true, true);
/// `(false, false, false, false)` -- no castling rights for either side.
pub const NO_RIGHTS: (bool, bool, bool, bool) = (false, false, false, false);
