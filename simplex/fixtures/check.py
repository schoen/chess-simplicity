#!/usr/bin/env python3
"""Check the expected verdict of every fixture with python-chess.

Usage: python3 check.py [moves.txt] [stalemate.txt]

Needs python-chess (`pip install chess`). Exits with status 1 if any case's
expected verdict differs from python-chess's, or if a case's position is one
python-chess considers invalid, such as a side without a king, unless a
`#! allow FLAG` line before the case allows that status flag.
"""

import os
import re
import sys

import chess

HERE = os.path.dirname(os.path.abspath(__file__))
RAW_SQUARE = re.compile(r"\((\d+),(\d+)\)")


def cases(path):
    """Yields (line number, allowed status flags, fields) for each case line in `path`."""
    allowed = set()
    with open(path) as f:
        for number, line in enumerate(f, 1):
            line = line.strip()
            if line.startswith("#! allow "):
                allowed.update(line[len("#! allow "):].split())
            elif not line:
                allowed = set()
            elif not line.startswith("#"):
                yield number, allowed, [field.strip() for field in line.split("|")]
                allowed = set()


def invalid_flags(fen, allowed):
    """The names of the status flags of `fen`'s position that aren't in `allowed`."""
    status = chess.Board(fen).status()
    return [flag.name for flag in chess.Status if flag and status & flag and flag.name not in allowed]


def legal_sequence(fen, moves):
    """Whether every move in `moves` is legal in turn, and if not, the first illegal one."""
    board = chess.Board(fen)
    for token in moves.split():
        if RAW_SQUARE.search(token):
            return False, token
        try:
            move = chess.Move.from_uci(token)
        except ValueError:
            return False, token
        if move not in board.legal_moves:
            return False, token
        board.push(move)
    return True, None


def check_moves(path):
    problems = 0
    for number, allowed, fields in cases(path):
        name, expected, fen, moves = fields
        legal, bad = legal_sequence(fen, moves)
        actual = "legal" if legal else "illegal"
        if actual != expected:
            problems += 1
            print(f"{path}:{number}: {name}: expected {expected}, python-chess says {actual}")
        flags = invalid_flags(fen, allowed)
        if flags:
            problems += 1
            print(f"{path}:{number}: {name}: invalid position: {', '.join(flags)}")
        if not legal and actual == expected and bad != moves.split()[-1]:
            print(f"{path}:{number}: {name}: note: rejected at {bad}, before the last move")
    return problems


def check_stalemate(path):
    problems = 0
    for number, allowed, fields in cases(path):
        name, expected, fen = fields
        board = chess.Board(fen)
        actual = "invalid" if board.is_check() else "valid"
        if actual != expected:
            problems += 1
            print(f"{path}:{number}: {name}: expected {expected}, python-chess says {actual}")
        flags = invalid_flags(fen, allowed)
        if flags:
            problems += 1
            print(f"{path}:{number}: {name}: invalid position: {', '.join(flags)}")
    return problems


def main():
    moves = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "moves.txt")
    stalemate = sys.argv[2] if len(sys.argv) > 2 else os.path.join(HERE, "stalemate.txt")
    problems = check_moves(moves) + check_stalemate(stalemate)
    print(f"{problems} problem(s)")
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
