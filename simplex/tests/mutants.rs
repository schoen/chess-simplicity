//! Mutation testing: would the rules cases notice a small bug in the contract?
//!
//! Each test applies one mutant from `mutants.txt` to the generated programs'
//! source, compiles the result and runs the cases of `rules.rs` against it
//! until one gets the wrong outcome. The test passes if a case catches the
//! mutant, and fails if the mutant survives every case, which means the
//! cases don't cover what the mutant breaks.
//!
//! A mutant's `@@ caught by` case runs first, so a mutant it still catches
//! takes one case. If it doesn't catch the mutant, the other cases run, and
//! the test fails, naming the case that did catch it so that the line can be
//! updated.
//!
//! The tests are ignored by default. Run them with
//! `simplex test --unit --ignored --test-threads 8`. Each test appends a row
//! to `target/mutants.tsv`: the mutant, `killed`, `killed-late` (not by its
//! `@@ caught by` case) or `survived`, the case that caught it, how many
//! cases ran, and seconds.

use std::fs::OpenOptions;
use std::io::Write;
use std::time::Instant;

use chess_simplex::fixtures::{ClaimCase, MoveCase, claim_cases, move_cases, outcome_fits};
use chess_simplex::mutants::{mutant, mutants};
use chess_simplex::programs::{CHESS_SOURCE, CHESS_STALEMATE_SOURCE, compile};
use simplex::elements::{TestContext, UnitMode};

enum Case {
    Move(MoveCase),
    Claim(ClaimCase),
}

impl Case {
    fn name(&self) -> &str {
        match self {
            Case::Move(c) => &c.name,
            Case::Claim(c) => &c.name,
        }
    }
}

/// Every case, taking one from each section in turn, so that cases of every
/// kind come early and a mutant is usually caught within a few dozen cases.
fn interleaved_cases() -> Vec<Case> {
    let mut sections: Vec<(String, Vec<Case>)> = Vec::new();
    let all = move_cases()
        .into_iter()
        .map(|c| (c.section.clone(), Case::Move(c)))
        .chain(claim_cases().into_iter().map(|c| (c.section.clone(), Case::Claim(c))));
    for (section, case) in all {
        match sections.iter_mut().find(|(s, _)| *s == section) {
            Some((_, cases)) => cases.push(case),
            None => sections.push((section, vec![case])),
        }
    }
    let mut queues: Vec<std::vec::IntoIter<Case>> = sections.into_iter().map(|(_, cases)| cases.into_iter()).collect();
    let mut interleaved = Vec::new();
    loop {
        let before = interleaved.len();
        for queue in &mut queues {
            interleaved.extend(queue.next());
        }
        if interleaved.len() == before {
            return interleaved;
        }
    }
}

fn leak(source: String) -> &'static str {
    Box::leak(source.into_boxed_str())
}

fn record(name: &str, result: &str, caught_by: &str, cases_run: usize, start: Instant) {
    let row = format!("{name}\t{result}\t{caught_by}\t{cases_run}\t{}\n", start.elapsed().as_secs());
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/target/mutants.tsv");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        // One write per row, so rows from parallel test processes don't interleave.
        let _ = file.write_all(row.as_bytes());
    }
}

fn check_mutant(context: &TestContext<UnitMode>, name: &str) {
    let start = Instant::now();
    let mutant = mutant(name);
    let mutate = |source: &str| leak(mutant.apply(source).unwrap_or_else(|err| panic!("{err}")));
    let moves = compile(mutate(CHESS_SOURCE));
    let claims = compile(mutate(CHESS_STALEMATE_SOURCE));

    let mut cases = interleaved_cases();
    if let Some(hint) = &mutant.caught_by {
        let at = cases
            .iter()
            .position(|c| c.name() == hint)
            .unwrap_or_else(|| panic!("mutant {name}: there is no case named {hint}"));
        let first = cases.remove(at);
        cases.insert(0, first);
    }
    for (index, case) in cases.iter().enumerate() {
        let (program, case_name, accept, witness) = match case {
            Case::Move(c) => (&moves, &c.name, c.legal, c.witness(&moves)),
            Case::Claim(c) => (&claims, &c.name, c.valid, c.witness(&claims)),
        };
        let outcome = context
            .run(program, witness)
            .unwrap_or_else(|err| panic!("mutant {name}, case {case_name}: {err}"));
        if !outcome_fits(outcome, accept) {
            if index == 0 && mutant.caught_by.is_some() {
                record(name, "killed", case_name, 1, start);
                return;
            }
            record(name, "killed-late", case_name, index + 1, start);
            panic!("mutant {name} is caught by {case_name}: put `@@ caught by {case_name}` in mutants.txt");
        }
    }
    record(name, "survived", "", cases.len(), start);
    panic!("mutant {name} survived all {} cases: no case covers what it breaks", cases.len());
}

/// Defines one ignored unit test per mutant in `mutants.txt`, and `MUTANTS`.
macro_rules! mutant_tests {
    ($($name:ident),* $(,)?) => {
        const MUTANTS: &[&str] = &[$(stringify!($name)),*];
        $(
            #[simplex::unit]
            #[ignore = "slow; run with simplex test --unit --ignored"]
            fn $name(context: TestContext<UnitMode>) -> anyhow::Result<()> {
                check_mutant(&context, stringify!($name));
                Ok(())
            }
        )*
    };
}

mutant_tests! {
    castle_kingside_ignores_rook,
    castle_kingside_ignores_check,
    castle_kingside_ignores_f_attacked,
    castle_kingside_ignores_g_attacked,
    castle_queenside_requires_b_safe,
    castle_queenside_ignores_b_occupied,
    castle_kingside_leaves_rook,
    rights_kept_when_rook_captured,
    rights_kept_when_king_moves,
    en_passant_keeps_captured_pawn,
    en_passant_right_never_expires,
    en_passant_ignores_self_check,
    en_passant_uses_plain_self_check,
    pieces_ignore_self_check,
    king_ignores_self_check,
    pawn_ignores_self_check,
    knight_attack_missing_direction,
    king_attack_missing_direction,
    pawn_attack_missing_direction,
    bishop_ray_missing,
    rays_one_square_short,
    path_check_one_square_short,
    double_push_from_any_rank,
    double_push_over_a_piece,
    pawn_captures_straight_ahead,
    promotion_to_king_allowed,
    promotion_always_to_queen,
    missing_promotion_accepted,
    coordinates_unchecked,
    source_coordinate_unchecked,
    capturing_own_pieces_allowed,
    moving_opponent_pieces_allowed,
    king_steps_two_squares,
    turn_does_not_pass,
    stalemate_claim_ignores_check,
}

/// Not ignored, and quick: every mutant in `mutants.txt` has a test,
/// applies to both programs, and names an existing case in `@@ caught by`.
#[simplex::unit]
fn every_mutant_has_a_test(_context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let all = mutants();
    let names: Vec<&str> = all.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, MUTANTS, "mutants in mutants.txt");
    let cases = interleaved_cases();
    for mutant in &all {
        if let Some(hint) = &mutant.caught_by {
            assert!(cases.iter().any(|c| c.name() == hint), "mutant {}: there is no case named {hint}", mutant.name);
        }
        for source in [CHESS_SOURCE, CHESS_STALEMATE_SOURCE] {
            mutant.apply(source).map_err(anyhow::Error::msg)?;
        }
    }
    Ok(())
}
