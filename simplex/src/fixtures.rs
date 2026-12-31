//! Test cases read from the fixture files in `fixtures/`, which describe
//! positions in FEN and moves in UCI notation. See the header of
//! `fixtures/moves.txt` for the format.

use simplex::elements::Program;
use simplex::{Outcome, Rejection};

use crate::board_literal::{custom_board, game_state, moves, mv};
use crate::witness::ChessWitness;

const MOVES: &str = include_str!("../fixtures/moves.txt");
const GENERATED: &str = include_str!("../fixtures/generated.txt");
const STALEMATE: &str = include_str!("../fixtures/stalemate.txt");

/// Whether `outcome` is right for a case that the program must accept
/// (`accept`) or reject. A rejection must come from the program itself: a
/// failed assertion, an explicit failure or an unwrap of `None`, and not,
/// for example, a witness that doesn't fit its budget.
#[must_use]
pub fn outcome_fits(outcome: Outcome, accept: bool) -> bool {
    match outcome {
        Outcome::Accepted => accept,
        Outcome::Rejected(Rejection::Assertion | Rejection::Panic | Rejection::Unwrap) => !accept,
        Outcome::Rejected(_) => false,
    }
}

/// A move sequence and whether the program must accept it.
#[derive(Clone, Debug)]
pub struct MoveCase {
    /// The case's name.
    pub name: String,
    /// The section of the fixture file the case is in.
    pub section: String,
    /// Whether every move is legal in turn.
    pub legal: bool,
    /// The `GameState` witness value.
    pub state: String,
    /// One `Move` witness value per move.
    pub steps: Vec<String>,
}

/// A stalemate claim and whether the program must accept it.
#[derive(Clone, Debug)]
pub struct ClaimCase {
    /// The case's name.
    pub name: String,
    /// The section of the fixture file the case is in.
    pub section: String,
    /// Whether the side to move may claim stalemate.
    pub valid: bool,
    /// The `Board` witness value.
    pub board: String,
    /// The side to move, `White` or `Black`.
    pub side_to_move: &'static str,
}

impl MoveCase {
    /// The padded witness for `program`, the move-sequence program.
    ///
    /// # Panics
    /// If `program` doesn't compile.
    #[must_use]
    pub fn witness(&self, program: &Program) -> ChessWitness {
        ChessWitness::new(program)
            .expect("program should expose its declared witness types")
            .set("INITIAL_STATE", self.state.clone())
            .set("MOVES", moves(self.steps.clone()))
            .with_budget_padding()
    }
}

impl ClaimCase {
    /// The padded witness for `program`, the stalemate-claim program.
    ///
    /// # Panics
    /// If `program` doesn't compile.
    #[must_use]
    pub fn witness(&self, program: &Program) -> ChessWitness {
        ChessWitness::new(program)
            .expect("program should expose its declared witness types")
            .set("BOARD", self.board.clone())
            .set("SIDE_TO_MOVE", format!("Color::{}", self.side_to_move))
            .with_budget_padding()
    }
}

/// Every case in `fixtures/moves.txt` and then `fixtures/generated.txt`, in
/// file order.
///
/// # Panics
/// If a file is malformed, naming the line.
#[must_use]
pub fn move_cases() -> Vec<MoveCase> {
    let mut cases = parse_move_cases(MOVES, "moves.txt");
    cases.extend(parse_move_cases(GENERATED, "generated.txt"));
    cases
}

fn parse_move_cases(text: &str, file: &str) -> Vec<MoveCase> {
    case_lines(text, file)
        .map(|(number, section, fields)| {
            let at = |msg: &str| format!("{file}:{number}: {msg}");
            let [name, verdict, fen, moves] = fields[..] else {
                panic!("{}", at("expected name | verdict | FEN | moves"));
            };
            let legal = match verdict {
                "legal" => true,
                "illegal" => false,
                _ => panic!("{}", at("verdict must be legal or illegal")),
            };
            let position = Position::parse(fen).unwrap_or_else(|e| panic!("{}", at(&e)));
            let steps = moves
                .split_whitespace()
                .map(|m| parse_move(m).unwrap_or_else(|e| panic!("{}", at(&e))))
                .collect::<Vec<_>>();
            assert!((1..=7).contains(&steps.len()), "{}", at("a case needs 1 to 7 moves"));
            MoveCase {
                name: name.to_string(),
                section,
                legal,
                state: position.game_state(),
                steps,
            }
        })
        .collect()
}

/// Every case in `fixtures/stalemate.txt`, in file order.
///
/// # Panics
/// If the file is malformed, naming the line.
#[must_use]
pub fn claim_cases() -> Vec<ClaimCase> {
    case_lines(STALEMATE, "stalemate.txt")
        .map(|(number, section, fields)| {
            let at = |msg: &str| format!("stalemate.txt:{number}: {msg}");
            let [name, verdict, fen] = fields[..] else {
                panic!("{}", at("expected name | verdict | FEN"));
            };
            let valid = match verdict {
                "valid" => true,
                "invalid" => false,
                _ => panic!("{}", at("verdict must be valid or invalid")),
            };
            let position = Position::parse(fen).unwrap_or_else(|e| panic!("{}", at(&e)));
            ClaimCase {
                name: name.to_string(),
                section,
                valid,
                board: position.board(),
                side_to_move: position.side_to_move,
            }
        })
        .collect()
}

/// The case named `name` in `fixtures/moves.txt` or `fixtures/generated.txt`.
///
/// # Panics
/// If there is no such case, or the file is malformed.
#[must_use]
pub fn move_case(name: &str) -> MoveCase {
    move_cases()
        .into_iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no move case is named {name}"))
}

/// The case named `name` in `fixtures/stalemate.txt`.
///
/// # Panics
/// If there is no such case, or the file is malformed.
#[must_use]
pub fn claim_case(name: &str) -> ClaimCase {
    claim_cases()
        .into_iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("fixtures/stalemate.txt has no case named {name}"))
}

/// The case lines of a fixture file: (line number, section, fields).
fn case_lines<'a>(text: &'a str, file: &'a str) -> impl Iterator<Item = (usize, String, Vec<&'a str>)> {
    let mut section = None;
    text.lines().enumerate().filter_map(move |(index, line)| {
        let line = line.trim();
        if let Some(name) = line.strip_prefix("## ") {
            section = Some(name.trim().to_string());
            None
        } else if line.is_empty() || line.starts_with('#') {
            None
        } else {
            let number = index + 1;
            let section = section.clone().unwrap_or_else(|| panic!("{file}:{number}: case before any section"));
            Some((number, section, line.split('|').map(str::trim).collect()))
        }
    })
}

/// A position read from FEN.
#[derive(Clone, Debug)]
pub struct Position {
    /// Each piece: `((rank, file), color, piece type)`, such as
    /// `((0, 4), "White", "King")`.
    pub pieces: Vec<((u8, u8), &'static str, &'static str)>,
    /// `White` or `Black`.
    pub side_to_move: &'static str,
    /// White kingside, white queenside, black kingside, black queenside.
    pub rights: (bool, bool, bool, bool),
    /// The en passant target square, `(rank, file)`.
    pub en_passant: Option<(u8, u8)>,
    /// The halfmove clock.
    pub halfmove_clock: u8,
}

impl Position {
    /// Reads a position from FEN.
    ///
    /// # Errors
    /// If the FEN is malformed.
    pub fn parse(fen: &str) -> Result<Self, String> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        let [placement, side, castling, en_passant, halfmove, _fullmove] = fields[..] else {
            return Err(format!("FEN needs 6 fields: {fen}"));
        };

        let ranks: Vec<&str> = placement.split('/').collect();
        if ranks.len() != 8 {
            return Err(format!("FEN placement needs 8 ranks: {placement}"));
        }
        let mut pieces = Vec::new();
        for (row, text) in ranks.iter().enumerate() {
            let rank = 7 - row as u8;
            let mut file = 0u8;
            for c in text.chars() {
                if let Some(empty) = c.to_digit(10) {
                    file += empty as u8;
                } else {
                    let color = if c.is_ascii_uppercase() { "White" } else { "Black" };
                    let kind = piece_type(c.to_ascii_lowercase()).ok_or(format!("unknown piece {c}"))?;
                    if file > 7 {
                        return Err(format!("rank {} is too long: {text}", rank + 1));
                    }
                    pieces.push(((rank, file), color, kind));
                    file += 1;
                }
            }
            if file != 8 {
                return Err(format!("rank {} doesn't have 8 squares: {text}", rank + 1));
            }
        }

        let side_to_move = match side {
            "w" => "White",
            "b" => "Black",
            _ => return Err(format!("side to move must be w or b: {side}")),
        };
        if castling != "-" && !castling.chars().all(|c| "KQkq".contains(c)) {
            return Err(format!("castling rights must be - or letters from KQkq: {castling}"));
        }
        let rights = (
            castling.contains('K'),
            castling.contains('Q'),
            castling.contains('k'),
            castling.contains('q'),
        );
        let en_passant = match en_passant {
            "-" => None,
            square => Some(parse_square(square)?),
        };
        let halfmove_clock = halfmove.parse().map_err(|_| format!("bad halfmove clock: {halfmove}"))?;

        Ok(Self {
            pieces,
            side_to_move,
            rights,
            en_passant,
            halfmove_clock,
        })
    }

    /// The `Board` witness value.
    #[must_use]
    pub fn board(&self) -> String {
        custom_board(&self.pieces)
    }

    /// The `GameState` witness value.
    #[must_use]
    pub fn game_state(&self) -> String {
        game_state(&self.board(), self.side_to_move, self.rights, self.en_passant, self.halfmove_clock)
    }
}

fn piece_type(c: char) -> Option<&'static str> {
    Some(match c {
        'p' => "Pawn",
        'n' => "Knight",
        'b' => "Bishop",
        'r' => "Rook",
        'q' => "Queen",
        'k' => "King",
        _ => return None,
    })
}

/// A square in algebraic notation (`e4`) or a raw `(rank,file)` pair.
fn parse_square(text: &str) -> Result<(u8, u8), String> {
    if let Some(inner) = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        let (rank, file) = inner.split_once(',').ok_or(format!("bad raw square: {text}"))?;
        let rank = rank.trim().parse().map_err(|_| format!("bad raw square: {text}"))?;
        let file = file.trim().parse().map_err(|_| format!("bad raw square: {text}"))?;
        return Ok((rank, file));
    }
    let bytes = text.as_bytes();
    if bytes.len() == 2 && (b'a'..=b'h').contains(&bytes[0]) && (b'1'..=b'8').contains(&bytes[1]) {
        Ok((bytes[1] - b'1', bytes[0] - b'a'))
    } else {
        Err(format!("bad square: {text}"))
    }
}

/// A move in UCI notation, whose squares may also be raw `(rank,file)`
/// pairs, as `(from, to, promotion)`, with the promotion as a `PieceType`
/// variant name.
///
/// # Errors
/// If the move is malformed.
pub fn parse_uci(text: &str) -> Result<((u8, u8), (u8, u8), Option<&'static str>), String> {
    let split = |t: &str| -> Option<usize> {
        if t.starts_with('(') {
            t.find(')').map(|i| i + 1)
        } else {
            (t.len() >= 2).then_some(2)
        }
    };
    let n = split(text).ok_or(format!("bad move: {text}"))?;
    let (from, rest) = text.split_at(n);
    let m = split(rest).ok_or(format!("bad move: {text}"))?;
    let (to, promotion) = rest.split_at(m);
    let promotion = match promotion {
        "" => None,
        p if p.len() == 1 => Some(piece_type(p.chars().next().unwrap_or(' ')).ok_or(format!("bad promotion: {text}"))?),
        _ => return Err(format!("bad move: {text}")),
    };
    Ok((parse_square(from)?, parse_square(to)?, promotion))
}

/// A move in UCI notation as a `Move` witness value.
fn parse_move(text: &str) -> Result<String, String> {
    let (from, to, promotion) = parse_uci(text)?;
    Ok(mv(from, to, promotion))
}
