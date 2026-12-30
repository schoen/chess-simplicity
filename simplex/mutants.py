#!/usr/bin/env python3
"""Mutation testing: does the unit-test suite notice small bugs in chess.simf?

Usage: python3 mutants.py [--threads N] [NAME...]

For each mutant (all of them, or those named), copies the project into
target/mutants/NAME, applies one small change to chess.simf, regenerates the
programs and runs `simplex test --unit`. A mutant is

- killed if a test fails: the suite noticed the bug;
- survived if every test passes: the suite has a gap;
- invalid if the mutated program doesn't compile.

Writes one row per mutant to target/mutants.tsv (name, result, first
failing test, seconds) and keeps each run's output in
target/mutants/NAME/output.txt. Runs the unmutated program first and stops
if it doesn't pass. All runs share one Cargo target directory, so only this
crate is rebuilt for each mutant.
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)

# (name, text in chess.simf, replacement). Each text must occur exactly once.
MUTANTS = [
    # Castling
    ("castle_kingside_ignores_rook",
     "let rook_present: bool = has_own_rook_at(board, (rank, 7), is_white_mover);",
     "let rook_present: bool = or(true, has_own_rook_at(board, (rank, 7), is_white_mover));"),
    ("castle_kingside_ignores_check",
     "not(is_square_attacked(board, king_square, by_opponent)),\n        and(not(is_square_attacked(board, f_square",
     "or(true, not(is_square_attacked(board, king_square, by_opponent))),\n        and(not(is_square_attacked(board, f_square"),
    ("castle_kingside_ignores_f_attacked",
     "and(not(is_square_attacked(board, f_square, by_opponent)), not(is_square_attacked(board, g_square, by_opponent)))",
     "and(or(true, not(is_square_attacked(board, f_square, by_opponent))), not(is_square_attacked(board, g_square, by_opponent)))"),
    ("castle_kingside_ignores_g_attacked",
     "and(not(is_square_attacked(board, f_square, by_opponent)), not(is_square_attacked(board, g_square, by_opponent)))",
     "and(not(is_square_attacked(board, f_square, by_opponent)), or(true, not(is_square_attacked(board, g_square, by_opponent))))"),
    ("castle_queenside_requires_b_safe",
     "and(not(is_square_attacked(board, d_square, by_opponent)), not(is_square_attacked(board, c_square, by_opponent)))",
     "and(not(is_square_attacked(board, d_square, by_opponent)), and(not(is_square_attacked(board, c_square, by_opponent)), not(is_square_attacked(board, b_square, by_opponent))))"),
    ("castle_queenside_ignores_b_occupied",
     "and(is_empty(get_square(board, c_square)), is_empty(get_square(board, b_square)))",
     "and(is_empty(get_square(board, c_square)), or(true, is_empty(get_square(board, b_square))))"),
    ("castle_kingside_leaves_rook",
     "apply_simple_move(board, (rank, 7), (rank, 5)) // rook h->f",
     "match true { true => board, false => apply_simple_move(board, (rank, 7), (rank, 5)), }"),
    ("rights_kept_when_rook_captured",
     "let touches_white_k_rook: bool = or(coords_equal(from, (0, 7)), coords_equal(to, (0, 7)));",
     "let touches_white_k_rook: bool = or(coords_equal(from, (0, 7)), and(false, coords_equal(to, (0, 7))));"),
    ("rights_kept_when_king_moves",
     "let touches_white_king: bool = coords_equal(from, (0, 4));",
     "let touches_white_king: bool = and(false, coords_equal(from, (0, 4)));"),
    # En passant
    ("en_passant_keeps_captured_pawn",
     "set_square(board, captured_square, None)",
     "match true { true => board, false => set_square(board, captured_square, None), }"),
    ("en_passant_right_never_expires",
     "let new_en_passant_target: Option<Coord> = next_en_passant_target(is_white_mover, mover_type, from, to);",
     "let new_en_passant_target: Option<Coord> = match next_en_passant_target(is_white_mover, mover_type, from, to) { None => en_passant_target, Some(t: Coord) => Some(t), };"),
    ("en_passant_ignores_self_check",
     "true => not(leaves_own_king_in_check_after_en_passant(board, is_white_mover, from, to)),",
     "true => or(true, not(leaves_own_king_in_check_after_en_passant(board, is_white_mover, from, to))),"),
    ("en_passant_uses_plain_self_check",
     "true => not(leaves_own_king_in_check_after_en_passant(board, is_white_mover, from, to)),",
     "true => not(leaves_own_king_in_check(board, is_white_mover, from, to)),"),
    # King safety
    ("pieces_ignore_self_check",
     "match and(is_none::<PieceType>(promotion), geometry_ok) {\n                    false => false,\n                    true => not(leaves_own_king_in_check(board, is_white_mover, from, to)),",
     "match and(is_none::<PieceType>(promotion), geometry_ok) {\n                    false => false,\n                    true => or(true, not(leaves_own_king_in_check(board, is_white_mover, from, to))),"),
    ("king_ignores_self_check",
     "false => match and(is_none::<PieceType>(promotion), is_king_step(from, to)) {\n                false => false,\n                true => not(leaves_own_king_in_check(board, is_white_mover, from, to)),",
     "false => match and(is_none::<PieceType>(promotion), is_king_step(from, to)) {\n                false => false,\n                true => or(true, not(leaves_own_king_in_check(board, is_white_mover, from, to))),"),
    ("pawn_ignores_self_check",
     "match and(geometry_ok, promotion_ok) {\n                false => false,\n                true => not(leaves_own_king_in_check(board, is_white_mover, from, to)),",
     "match and(geometry_ok, promotion_ok) {\n                false => false,\n                true => or(true, not(leaves_own_king_in_check(board, is_white_mover, from, to))),"),
    ("knight_attack_missing_direction",
     "or(c1, or(c2, or(c3, or(c4, or(c5, or(c6, or(c7, c8)))))))",
     "or(c1, or(c2, or(c3, or(c4, or(c5, or(c6, or(c7, and(false, c8))))))))"),
    ("king_attack_missing_direction",
     "or(n, or(s, or(e, or(w, or(ne, or(nw, or(se, sw)))))))",
     "or(n, or(s, or(e, or(w, or(ne, or(nw, or(se, and(false, sw))))))))"),
    ("pawn_attack_missing_direction",
     "let c2: bool = is_matching_pawn_at(board, coord_offset(target, behind, 1, Some(true), 1), by_white);\n    or(c1, c2)",
     "let c2: bool = is_matching_pawn_at(board, coord_offset(target, behind, 1, Some(true), 1), by_white);\n    or(c1, and(false, c2))"),
    ("bishop_ray_missing",
     "is_sliding_attacker_in_direction(sw, by_white, false),",
     "and(false, is_sliding_attacker_in_direction(sw, by_white, false)),"),
    ("rays_one_square_short",
     "None => f6,",
     "None => match true { true => None, false => f6, },"),
    ("path_check_one_square_short",
     "let ok6: bool = or(reached6, is_empty(get_square(board, (r6, f6))));",
     "let ok6: bool = or(true, or(reached6, is_empty(get_square(board, (r6, f6)))));"),
    # Pawns and promotion
    ("double_push_from_any_rank",
     "jet::eq_8(fr, start_rank),",
     "or(true, jet::eq_8(fr, start_rank)),"),
    ("double_push_over_a_piece",
     "is_empty(get_square(board, (forward, ff))),",
     "or(true, is_empty(get_square(board, (forward, ff)))),"),
    ("pawn_captures_straight_ahead",
     "and(jet::eq_8(abs_diff_8(tf, ff), 1), not(is_empty(get_square(board, (tr, tf))))),",
     "and(jet::le_8(abs_diff_8(tf, ff), 1), not(is_empty(get_square(board, (tr, tf))))),"),
    ("promotion_to_king_allowed",
     "PieceType::Pawn => false,\n        PieceType::King => false,\n    }",
     "PieceType::Pawn => false,\n        PieceType::King => true,\n    }"),
    ("promotion_always_to_queen",
     "true => white_piece(promotion),\n        false => black_piece(promotion),",
     "true => white_piece(match true { true => PieceType::Queen, false => promotion, }),\n        false => black_piece(match true { true => PieceType::Queen, false => promotion, }),"),
    ("missing_promotion_accepted",
     "None => not(must_promote),",
     "None => or(true, not(must_promote)),"),
    # Basics
    ("coordinates_unchecked",
     "match and(is_valid_coord(from), is_valid_coord(to)) {",
     "match and(is_valid_coord(from), or(true, is_valid_coord(to))) {"),
    ("source_coordinate_unchecked",
     "match and(is_valid_coord(from), is_valid_coord(to)) {",
     "match and(or(true, is_valid_coord(from)), is_valid_coord(to)) {"),
    ("capturing_own_pieces_allowed",
     "match and(right_color, not(destination_own_color)) {",
     "match and(right_color, or(true, not(destination_own_color))) {"),
    ("moving_opponent_pieces_allowed",
     "match and(right_color, not(destination_own_color)) {",
     "match and(or(true, right_color), not(destination_own_color)) {"),
    ("king_steps_two_squares",
     "let close: bool = and(jet::le_8(dr, 1), jet::le_8(df, 1));",
     "let close: bool = and(jet::le_8(dr, 2), jet::le_8(df, 1));"),
    ("turn_does_not_pass",
     "Color::White => Color::Black,\n        Color::Black => Color::White,",
     "Color::White => Color::White,\n        Color::Black => Color::White,"),
    ("stalemate_claim_ignores_check",
     "not(is_in_check(board, is_white_to_move))",
     "or(true, not(is_in_check(board, is_white_to_move)))"),
]


def prepare(name, mutation):
    """Copies the project to target/mutants/NAME with `mutation` (old, new) applied, and regenerates."""
    work = os.path.join(HERE, "target", "mutants", name)
    shutil.rmtree(work, ignore_errors=True)
    os.makedirs(work)
    shutil.copy(os.path.join(ROOT, "chess.simf"), work)
    shutil.copytree(HERE, os.path.join(work, "simplex"), ignore=shutil.ignore_patterns("target", "__pycache__"))
    if mutation:
        path = os.path.join(work, "chess.simf")
        source = open(path).read()
        old, new = mutation
        count = source.count(old)
        if count != 1:
            raise SystemExit(f"{name}: the text to replace occurs {count} times in chess.simf")
        open(path, "w").write(source.replace(old, new))
    subprocess.run(["./regenerate.sh"], cwd=os.path.join(work, "simplex"), check=True, stdout=subprocess.DEVNULL)
    return work


def run(work, threads):
    """Runs the unit tests in `work`. Returns (exit status, output)."""
    env = dict(os.environ, CARGO_TARGET_DIR=os.path.join(HERE, "target", "mutants-cargo"))
    env.pop("CHESS_COST_REPORT", None)
    result = subprocess.run(
        ["simplex", "test", "--unit", "--test-threads", str(threads)],
        cwd=os.path.join(work, "simplex"), env=env,
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    with open(os.path.join(work, "output.txt"), "w") as f:
        f.write(result.stdout)
    return result.returncode, result.stdout


def classify(status, output):
    if status == 0:
        return "survived", ""
    if "program should compile" in output:
        return "invalid", ""
    failed = re.search(r"FAIL \[[^\]]*\]\s+(?:\(\s*\d+/\d+\)\s+)?(\S+)\s+(\S+)", output)
    return "killed", failed.group(2) if failed else "?"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("names", nargs="*")
    args = parser.parse_args()

    selected = [m for m in MUTANTS if not args.names or m[0] in args.names]
    unknown = set(args.names) - {m[0] for m in MUTANTS}
    if unknown:
        raise SystemExit(f"unknown mutants: {', '.join(sorted(unknown))}")
    source = open(os.path.join(ROOT, "chess.simf")).read()
    for name, old, _ in selected:
        if source.count(old) != 1:
            raise SystemExit(f"{name}: the text to replace occurs {source.count(old)} times in chess.simf")

    print("baseline (no mutation) ...", flush=True)
    status, _ = run(prepare("baseline", None), args.threads)
    if status != 0:
        raise SystemExit("the unmutated program fails its tests; see target/mutants/baseline/output.txt")

    report = os.path.join(HERE, "target", "mutants.tsv")
    with open(report, "w") as f:
        f.write("mutant\tresult\tfirst_failure\tseconds\n")
    for index, (name, old, new) in enumerate(selected, 1):
        print(f"[{index}/{len(selected)}] {name} ...", end=" ", flush=True)
        start = time.time()
        result, failure = classify(*run(prepare(name, (old, new)), args.threads))
        seconds = round(time.time() - start)
        print(f"{result} {failure} ({seconds}s)", flush=True)
        with open(report, "a") as f:
            f.write(f"{name}\t{result}\t{failure}\t{seconds}\n")
    print(f"results in {report}")


if __name__ == "__main__":
    sys.exit(main())
