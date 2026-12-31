//! Unit tests of the game covenant: each runs one spend of a game output in
//! a transaction built here, without a node. The covenant keeps the halfmove
//! clock unchanged, so every position here has a halfmove clock of 0.

use chess_simplex::fixtures::outcome_fits;
use chess_simplex::game::{Game, Phase, START, move_action, refute_action};
use simplex::Outcome;
use simplex::elements::{TestContext, UnitMode};

/// The starting position after 1. e4.
const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
/// Black to move and stalemated.
const STALEMATE: &str = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";
/// Black to move and in check.
const IN_CHECK: &str = "7k/8/6K1/8/8/8/8/7Q b - - 0 1";
/// Black to move, not in check, with legal moves (h8g8 and h8h7).
const NOT_STALEMATE: &str = "7k/8/5K2/8/8/8/8/8 b - - 0 1";

fn accepted(outcome: anyhow::Result<Outcome>) {
    let outcome = outcome.unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(outcome, Outcome::Accepted);
}

fn rejected(outcome: anyhow::Result<Outcome>) {
    let outcome = outcome.unwrap_or_else(|err| panic!("{err}"));
    assert!(outcome_fits(outcome, false), "expected the covenant to reject the spend, got {outcome}");
}

#[simplex::unit]
fn game_moves(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let game = Game::new(&context);
    let start = game.state(START, Phase::Playing);
    let after = game.state(AFTER_E4, Phase::Playing);
    let e4 = move_action("e2e4", false);
    let next = || vec![game.game_output(&after)];

    accepted(game.run(&context, &start, &e4, next(), 0, Some(&game.white)));

    // Signed by the wrong player, or by neither player.
    rejected(game.run(&context, &start, &e4, next(), 0, Some(&game.black)));
    rejected(game.run(&context, &start, &e4, next(), 0, None));
    // An illegal move.
    rejected(game.run(&context, &start, &move_action("e2e5", false), next(), 0, Some(&game.white)));
    // The next game output commits to the wrong state, or holds too little.
    let stale = vec![game.game_output(&start)];
    rejected(game.run(&context, &start, &e4, stale, 0, Some(&game.white)));
    let short = vec![game.output(game.game_script(&after), game.pool() - 1)];
    rejected(game.run(&context, &start, &e4, short, 0, Some(&game.white)));
    // The pool paid out instead.
    rejected(game.run(&context, &start, &e4, vec![game.white_wins()], 0, Some(&game.white)));
    // No moves while a stalemate claim is pending.
    let claimed = game.state(START, Phase::StalemateClaimed);
    rejected(game.run(&context, &claimed, &e4, next(), 0, Some(&game.white)));
    Ok(())
}

#[simplex::unit]
fn game_draws(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let game = Game::new(&context);
    let start = game.state(START, Phase::Playing);
    let offered = game.state(AFTER_E4, Phase::DrawOffered);

    // A move with a draw offer leads to the offered phase.
    let offer = move_action("e2e4", true);
    accepted(game.run(&context, &start, &offer, vec![game.game_output(&offered)], 0, Some(&game.white)));
    let not_offered = game.state(AFTER_E4, Phase::Playing);
    rejected(game.run(&context, &start, &offer, vec![game.game_output(&not_offered)], 0, Some(&game.white)));

    // The player to move accepts, and the pool is split.
    accepted(game.run(&context, &offered, "Action::AcceptDraw", game.split(), 0, Some(&game.black)));
    // Only the player to move may accept, only an offer that stands, and only for a split.
    rejected(game.run(&context, &offered, "Action::AcceptDraw", game.split(), 0, Some(&game.white)));
    rejected(game.run(&context, &not_offered, "Action::AcceptDraw", game.split(), 0, Some(&game.black)));
    rejected(game.run(&context, &offered, "Action::AcceptDraw", vec![game.black_wins()], 0, Some(&game.black)));

    // Moving declines the offer.
    let after_e5 = game.state("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 1", Phase::Playing);
    accepted(game.run(
        &context,
        &offered,
        &move_action("e7e5", false),
        vec![game.game_output(&after_e5)],
        0,
        Some(&game.black),
    ));
    Ok(())
}

#[simplex::unit]
fn game_resignation(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let game = Game::new(&context);
    let start = game.state(START, Phase::Playing);

    // Either player may resign at any time, even when it isn't their turn.
    accepted(game.run(&context, &start, "Action::Resign(Color::Black)", vec![game.white_wins()], 0, Some(&game.black)));
    accepted(game.run(&context, &start, "Action::Resign(Color::White)", vec![game.black_wins()], 0, Some(&game.white)));

    // Only the resigning player may sign, and the opponent takes the pool.
    rejected(game.run(&context, &start, "Action::Resign(Color::Black)", vec![game.white_wins()], 0, Some(&game.white)));
    rejected(game.run(&context, &start, "Action::Resign(Color::Black)", vec![game.black_wins()], 0, Some(&game.black)));
    Ok(())
}

#[simplex::unit]
fn game_timeouts(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let game = Game::new(&context);
    let start = game.state(START, Phase::Playing);
    let limit = game.move_timeout;

    // Anyone may end the game once White has run out of time, and Black takes the pool.
    accepted(game.run(&context, &start, "Action::Timeout", vec![game.black_wins()], limit, None));
    rejected(game.run(&context, &start, "Action::Timeout", vec![game.black_wins()], limit - 1, None));
    rejected(game.run(&context, &start, "Action::Timeout", vec![game.white_wins()], limit, None));

    // A pending stalemate claim ends by refutation or by its own window instead.
    let claimed = game.state(STALEMATE, Phase::StalemateClaimed);
    rejected(game.run(&context, &claimed, "Action::Timeout", vec![game.white_wins()], limit, None));
    Ok(())
}

#[simplex::unit]
fn game_stalemate_claims(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let game = Game::new(&context);
    let window = game.claim_window;

    // The player to move claims stalemate, and the claim is recorded.
    let position = game.state(STALEMATE, Phase::Playing);
    let claimed = game.state(STALEMATE, Phase::StalemateClaimed);
    let claim = "Action::ClaimStalemate";
    accepted(game.run(&context, &position, claim, vec![game.game_output(&claimed)], 0, Some(&game.black)));
    rejected(game.run(&context, &position, claim, vec![game.game_output(&claimed)], 0, Some(&game.white)));
    rejected(game.run(&context, &position, claim, vec![game.game_output(&position)], 0, Some(&game.black)));

    // A player in check can't claim stalemate.
    let in_check = game.state(IN_CHECK, Phase::Playing);
    let in_check_claimed = game.state(IN_CHECK, Phase::StalemateClaimed);
    rejected(game.run(&context, &in_check, claim, vec![game.game_output(&in_check_claimed)], 0, Some(&game.black)));

    // An unrefuted claim splits the pool once its window has passed.
    let finalize = "Action::FinalizeStalemate";
    accepted(game.run(&context, &claimed, finalize, game.split(), window, None));
    rejected(game.run(&context, &claimed, finalize, game.split(), window - 1, None));
    rejected(game.run(&context, &position, finalize, game.split(), window, None));

    // Anyone may refute a false claim with a legal move for the claimant,
    // and the claimant forfeits.
    let false_claim = game.state(NOT_STALEMATE, Phase::StalemateClaimed);
    accepted(game.run(&context, &false_claim, &refute_action("h8g8"), vec![game.white_wins()], 0, None));
    rejected(game.run(&context, &false_claim, &refute_action("h8g8"), vec![game.black_wins()], 0, None));
    // An illegal move doesn't refute it: g7 is next to White's king.
    rejected(game.run(&context, &false_claim, &refute_action("h8g7"), vec![game.white_wins()], 0, None));
    // Nor can a true claim be refuted.
    rejected(game.run(&context, &claimed, &refute_action("h8g8"), vec![game.white_wins()], 0, None));
    Ok(())
}

#[simplex::unit]
fn game_challenges(context: TestContext<UnitMode>) -> anyhow::Result<()> {
    let game = Game::new(&context);
    let challenge = game.challenge(START);
    let started = game.state(START, Phase::Playing);
    let join = game.join_action();
    let joined = || vec![game.game_output(&started)];

    // Black joins, adding the second stake, and the game begins.
    accepted(game.run(&context, &challenge, &join, joined(), 0, Some(&game.black)));
    // The joiner must hold the key they name.
    rejected(game.run(&context, &challenge, &join, joined(), 0, Some(&game.stranger)));
    // The game output must hold both stakes, and commit to the joiner.
    let short = vec![game.output(game.game_script(&started), game.stake)];
    rejected(game.run(&context, &challenge, &join, short, 0, Some(&game.black)));
    let mut misnamed = started.clone();
    misnamed.players.black_payout = misnamed.players.white_payout;
    rejected(game.run(&context, &challenge, &join, vec![game.game_output(&misnamed)], 0, Some(&game.black)));
    // A game that has begun can't be joined.
    rejected(game.run(&context, &started, &join, joined(), 0, Some(&game.black)));

    // White may cancel a challenge nobody has joined, and takes the stake back.
    let refund = || vec![game.output(game.white_payout.clone(), game.stake)];
    accepted(game.run(&context, &challenge, "Action::Cancel", refund(), 0, Some(&game.white)));
    rejected(game.run(&context, &challenge, "Action::Cancel", refund(), 0, Some(&game.black)));
    rejected(game.run(&context, &started, "Action::Cancel", refund(), 0, Some(&game.white)));

    // Nobody can move, resign or claim a timeout before an opponent joins.
    let after_e4 = vec![game.game_output(&game.state(AFTER_E4, Phase::Playing))];
    rejected(game.run(&context, &challenge, &move_action("e2e4", false), after_e4, 0, Some(&game.white)));
    rejected(game.run(&context, &challenge, "Action::Resign(Color::White)", vec![game.black_wins()], 0, Some(&game.white)));
    rejected(game.run(&context, &challenge, "Action::Timeout", vec![game.black_wins()], game.move_timeout, None));
    Ok(())
}
