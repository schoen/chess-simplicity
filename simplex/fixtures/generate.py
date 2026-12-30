#!/usr/bin/env python3
"""Generate fixtures/generated.txt from a few standard move-generator test positions.

Usage: python3 generate.py [output]

Needs python-chess (`pip install chess`). For each position, writes every
legal move as a legal case, and as illegal cases:

- every move that follows the piece's movement rules but leaves the
  mover's king in check, with a control that removes the piece responsible;
- for each piece, the nearest move blocked by another piece, with a control
  that removes the blocker, and the nearest destination outside the piece's
  movement pattern, with control `none`;
- every pawn move to the last rank without a promotion piece.

The output is deterministic. Sections hold at most SECTION_SIZE cases, so
that the unit tests, which run one section per test, stay parallel. The
script prints the section names for the list in tests/rules.rs.
"""

import os
import sys

import chess

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import check  # noqa: E402

SECTION_SIZE = 40

# Positions from the Chess Programming Wiki's "Perft Results" page, which
# move generators are commonly tested against.
POSITIONS = [
    ("kiwipete", "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
     "Perft position 2 (\"Kiwipete\"): castling both ways for both sides, pins,\n"
     "and pawns one step from promotion."),
    ("kiwipete_black", None,
     "Kiwipete with the colors swapped and the board flipped, so that Black is\n"
     "to move."),
    ("perft3", "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
     "Perft position 3: a sparse endgame with a king on the same rank as an\n"
     "enemy rook, where pawn moves and en passant can expose it."),
    ("perft4", "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
     "Perft position 4: White is in check, with promotions available to both\n"
     "sides."),
    ("perft5", "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
     "Perft position 5: a promotion by capture, and a knight forking the\n"
     "king's side."),
]


def resolve_fen(name, fen):
    if fen is not None:
        return fen
    source = dict((n, f) for n, f, _ in POSITIONS if f is not None)[name.removesuffix("_black")]
    return chess.Board(source).mirror().fen()


def removal_control(board, move):
    """A `remove SQ` control that makes `move` legal in a valid position, or None."""
    for square in sorted(board.piece_map()):
        if square in (move.from_square, move.to_square) or board.piece_type_at(square) == chess.KING:
            continue
        edited = board.copy(stack=False)
        edited.remove_piece_at(square)
        if edited.status() == chess.STATUS_VALID and move in edited.legal_moves:
            return f"remove {chess.square_name(square)}"
    return None


def distance(move):
    return chess.square_distance(move.from_square, move.to_square)


def illegal_cases(board):
    """Yields (move, control, comment) for the illegal cases of `board`."""
    legal = set(board.legal_moves)
    pseudo = set(board.pseudo_legal_moves)

    for move in sorted(pseudo - legal, key=lambda m: m.uci()):
        control = removal_control(board, move)
        if control:
            yield move, control, "Leaves the king in check."

    for square in sorted(board.pieces(chess.PAWN, board.turn) | board.pieces(chess.KNIGHT, board.turn)
                         | board.pieces(chess.BISHOP, board.turn) | board.pieces(chess.ROOK, board.turn)
                         | board.pieces(chess.QUEEN, board.turn) | board.pieces(chess.KING, board.turn)):
        piece = board.piece_at(square)
        candidates = []
        for target in chess.SQUARES:
            if target == square:
                continue
            promotion = chess.QUEEN if piece.piece_type == chess.PAWN and chess.square_rank(target) in (0, 7) else None
            move = chess.Move(square, target, promotion)
            if board.is_pseudo_legal(move) or board.is_castling(move):
                continue
            candidates.append(move)
        candidates.sort(key=lambda m: (distance(m), m.uci()))
        blocked = next(((m, c) for m in candidates if (c := removal_control(board, m))), None)
        if blocked:
            yield blocked[0], blocked[1], "Blocked by another piece."
        pattern = next((m for m in candidates if check.illegal_everywhere(board, m.uci())), None)
        if pattern:
            yield pattern, "none", "Not a move this piece can make."

    for move in sorted(legal, key=lambda m: m.uci()):
        if move.promotion == chess.QUEEN:
            yield chess.Move(move.from_square, move.to_square), "none", "A pawn reaching the last rank must promote."


def position_cases(name, fen):
    board = chess.Board(fen)
    cases = []
    for move in sorted(board.legal_moves, key=lambda m: m.uci()):
        cases.append((f"{name}_legal_{move.uci()}", "legal", move.uci(), None, board.san(move)))
    seen = set()
    for move, control, comment in illegal_cases(board):
        if move.uci() in seen:
            continue
        seen.add(move.uci())
        cases.append((f"{name}_illegal_{move.uci()}", "illegal", move.uci(), control, comment))
    return cases


def main():
    output = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "generated.txt")
    sections = []
    with open(output, "w") as f:
        f.write("# GENERATED by generate.py -- do not edit by hand.\n")
        f.write("#\n# Every legal move, and controlled illegal moves, from standard\n")
        f.write("# move-generator test positions. The format is that of moves.txt.\n")
        for name, fen, description in POSITIONS:
            fen = resolve_fen(name, fen)
            cases = position_cases(name, fen)
            chunks = [cases[i:i + SECTION_SIZE] for i in range(0, len(cases), SECTION_SIZE)]
            for index, chunk in enumerate(chunks, 1):
                section = name if len(chunks) == 1 else f"{name}_{index}"
                sections.append(section)
                f.write(f"\n## {section}\n\n")
                for line in description.split("\n"):
                    f.write(f"# {line}\n")
                for case_name, verdict, move, control, comment in chunk:
                    f.write(f"\n# {comment}\n")
                    if control:
                        f.write(f"#! control: {control}\n")
                    f.write(f"{case_name} | {verdict} | {fen} | {move}\n")
            print(f"{name}: {len(cases)} cases", file=sys.stderr)
    print(", ".join(sections))


if __name__ == "__main__":
    main()
