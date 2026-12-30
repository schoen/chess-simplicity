#!/usr/bin/env python3
"""Check every fixture with python-chess.

Usage: python3 check.py [FILE...]

Checks moves.txt, generated.txt and stalemate.txt by default. A file whose
name starts with "stalemate" holds stalemate claims; any other, move cases.

Needs python-chess (`pip install chess`). Exits with status 1 if any check
fails:

- A case's expected verdict must match python-chess's, and an illegal move
  sequence must be rejected at its last move.
- A case's position must be one that python-chess considers valid, unless
  a `#! allow FLAG` line before the case allows that status flag.
- An illegal case or invalid claim needs a `#! control:` line before it.
  Either the line gives edits that make the case legal, which shows what
  makes it illegal, or it says `none` for a move that's illegal in any
  position. See the header of moves.txt for the edits.
"""

import os
import re
import sys

import chess

HERE = os.path.dirname(os.path.abspath(__file__))
RAW_SQUARE = re.compile(r"\((\d+),(\d+)\)")


class Case:
    def __init__(self, path, number, fields, directives):
        self.where = f"{path}:{number}: {fields[0]}"
        self.fields = fields
        self.allowed = set()
        self.control = None
        for directive in directives:
            if directive.startswith("allow "):
                self.allowed.update(directive[len("allow "):].split())
            elif directive.startswith("control:"):
                self.control = directive[len("control:"):].strip()
            else:
                raise SystemExit(f"{self.where}: unknown directive #! {directive}")


def cases(path):
    """Yields a Case for each case line in `path`, with the `#!` directives before it."""
    directives = []
    with open(path) as f:
        for number, line in enumerate(f, 1):
            line = line.strip()
            if line.startswith("#!"):
                directives.append(line[2:].strip())
            elif not line:
                directives = []
            elif not line.startswith("#"):
                yield Case(path, number, [field.strip() for field in line.split("|")], directives)
                directives = []


def invalid_flags(board, allowed):
    """The names of the status flags of `board`'s position that aren't in `allowed`."""
    status = board.status()
    return [flag.name for flag in chess.Status if flag and status & flag and flag.name not in allowed]


def parse_move(token):
    """The move for a UCI token, or None for a raw square or anything else python-chess can't read."""
    if RAW_SQUARE.search(token):
        return None
    try:
        return chess.Move.from_uci(token)
    except ValueError:
        return None


def own_rook_capture(board, move):
    """Whether `move` is a king moving onto its own rook, which python-chess reads as castling but the contract doesn't."""
    target = board.piece_at(move.to_square)
    return board.is_castling(move) and target is not None and target.color == board.turn


def play(fen, moves):
    """Plays `moves` from `fen` while they're legal. Returns the board, and the first illegal token or None."""
    board = chess.Board(fen)
    for token in moves.split():
        move = parse_move(token)
        if move is None or move not in board.legal_moves or own_rook_capture(board, move):
            return board, token
        board.push(move)
    return board, None


def apply_edits(fen, moves, control):
    """The FEN and moves after the control's edits."""
    board = chess.Board(fen)
    for edit in control.split(";"):
        words = edit.split()
        match words:
            case ["remove", square]:
                board.remove_piece_at(chess.parse_square(square))
            case ["put", square, piece]:
                board.set_piece_at(chess.parse_square(square), chess.Piece.from_symbol(piece))
            case ["castling", rights]:
                board.set_castling_fen(rights)
            case ["turn", side] if side in ("w", "b"):
                board.turn = side == "w"
            case ["ep", square]:
                board.ep_square = None if square == "-" else chess.parse_square(square)
            case ["moves", *tokens] if tokens:
                moves = " ".join(tokens)
            case _:
                raise ValueError(f"unknown edit: {edit.strip()}")
    return board.fen(en_passant="fen"), moves


def illegal_everywhere(board, token):
    """Whether the move `token` stays illegal on `board` cleared down to the kings, the moving piece and the destination's occupant."""
    move = parse_move(token)
    if move is None or own_rook_capture(board, move):
        return True
    keep = {move.from_square, move.to_square} | {board.king(chess.WHITE), board.king(chess.BLACK)}
    bare = board.copy(stack=False)
    for square in chess.SQUARES:
        if square not in keep:
            bare.remove_piece_at(square)
    return move not in bare.legal_moves


def check_control(case, fen, moves, board_before_last, last, legal_after):
    """Problems with an illegal case's control. `legal_after(fen, moves)` says whether an edited case is legal."""
    if case.control is None:
        return ["illegal case without a #! control: line"]
    if case.control == "none":
        if illegal_everywhere(board_before_last, last):
            return []
        return [f"control none, but {last} is legal once the other pieces are removed"]
    try:
        edited_fen, edited_moves = apply_edits(fen, moves, case.control)
    except ValueError as err:
        return [f"control: {err}"]
    problems = []
    flags = invalid_flags(chess.Board(edited_fen), case.allowed)
    if flags:
        problems.append(f"control gives an invalid position: {', '.join(flags)}")
    if not legal_after(edited_fen, edited_moves):
        problems.append("control doesn't make the case legal")
    return problems


def check_move_case(case):
    name, expected, fen, moves = case.fields
    board, bad = play(fen, moves)
    actual = "legal" if bad is None else "illegal"
    problems = []
    if actual != expected:
        problems.append(f"expected {expected}, python-chess says {actual}")
    flags = invalid_flags(chess.Board(fen), case.allowed)
    if flags:
        problems.append(f"invalid position: {', '.join(flags)}")
    if expected == "illegal" and bad is not None:
        if bad != moves.split()[-1]:
            problems.append(f"rejected at {bad}, before the last move")
        else:
            problems += check_control(case, fen, moves, board, bad, lambda f, m: play(f, m)[1] is None)
    elif case.control is not None:
        problems.append("#! control: on a legal case")
    return problems


def check_claim_case(case):
    name, expected, fen = case.fields
    board = chess.Board(fen)
    actual = "invalid" if board.is_check() else "valid"
    problems = []
    if actual != expected:
        problems.append(f"expected {expected}, python-chess says {actual}")
    flags = invalid_flags(board, case.allowed)
    if flags:
        problems.append(f"invalid position: {', '.join(flags)}")
    if expected == "invalid":
        if case.control == "none":
            problems.append("an invalid claim always depends on the position; control none doesn't apply")
        else:
            problems += check_control(case, fen, "", board, None, lambda f, m: not chess.Board(f).is_check())
    elif case.control is not None:
        problems.append("#! control: on a valid claim")
    return problems


def main():
    paths = sys.argv[1:] or [os.path.join(HERE, name) for name in ("moves.txt", "generated.txt", "stalemate.txt")]
    problems = 0
    for path in paths:
        check = check_claim_case if os.path.basename(path).startswith("stalemate") else check_move_case
        for case in cases(path):
            for problem in check(case):
                problems += 1
                print(f"{case.where}: {problem}")
    print(f"{problems} problem(s)")
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
