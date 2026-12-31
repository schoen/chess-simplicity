//! Spends of the game covenant whose input has no `ProgramSignature`, so that
//! `SIGNATURE` stays all zeros, run through the default wallet with
//! `context.run_in` when there's no signer. rustc 1.91.1 miscompiled this
//! `match` (see `run` below) into passing a null wallet, which crashed these
//! tests; they check that the toolchain in use runs them correctly.

use chess_simplex::fixtures::outcome_fits;
use chess_simplex::game::{Game, GameState, Phase, START, move_action};
use simplex::Outcome;
use simplex::elements::{OutPoint, PartialOutput, TestContext, UnitMode, Utxo, Wallet};

const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
const STALEMATE: &str = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";

/// Runs a spend signed by `signer`, or unsigned and run with the default
/// wallet.
fn run(
    context: &TestContext<UnitMode>,
    game: &Game,
    state: &GameState,
    action: &str,
    outputs: Vec<PartialOutput>,
    age: u16,
    signer: Option<&Wallet>,
) -> Outcome {
    let utxo = Utxo::explicit(OutPoint::default(), game.game_script(state), game.pool(), game.asset);
    let dt = game.draft(state, utxo, action, outputs, Some(age), signer.is_some());
    let outcome = match signer {
        Some(wallet) => context.run_in_signed_by(&dt, 0, wallet),
        None => context.run_in(&dt, 0),
    };
    outcome.unwrap_or_else(|err| panic!("{err}"))
}

#[simplex::unit]
fn game_unsigned_timeout_first(context: TestContext<UnitMode>) {
    let game = Game::new(&context);
    let start = GameState::new(START, Phase::Playing);
    let outcome = run(&context, &game, &start, "Action::Timeout", vec![game.black_wins()], game.move_timeout, None);
    assert_eq!(outcome, Outcome::Accepted);
}

#[simplex::unit]
fn game_unsigned_move_after_signed_moves(context: TestContext<UnitMode>) {
    let game = Game::new(&context);
    let start = GameState::new(START, Phase::Playing);
    let after = GameState::new(AFTER_E4, Phase::Playing);
    let e4 = move_action("e2e4", false);
    let next = || vec![game.game_output(&after)];

    assert_eq!(run(&context, &game, &start, &e4, next(), 0, Some(&game.white)), Outcome::Accepted);
    assert!(outcome_fits(run(&context, &game, &start, &e4, next(), 0, Some(&game.black)), false));
    // A move needs the mover's signature, and SIGNATURE is all zeros.
    assert!(outcome_fits(run(&context, &game, &start, &e4, next(), 0, None), false));
}

#[simplex::unit]
fn game_unsigned_finalize_after_signed_claims(context: TestContext<UnitMode>) {
    let game = Game::new(&context);
    let position = GameState::new(STALEMATE, Phase::Playing);
    let claimed = GameState::new(STALEMATE, Phase::StalemateClaimed);
    let claim = "Action::ClaimStalemate";

    assert_eq!(
        run(&context, &game, &position, claim, vec![game.game_output(&claimed)], 0, Some(&game.black)),
        Outcome::Accepted
    );
    for signer in [&game.white, &game.black, &game.white] {
        // Wrong signer, or the wrong next state.
        let outputs = vec![game.game_output(&position)];
        assert!(outcome_fits(run(&context, &game, &position, claim, outputs, 0, Some(signer)), false));
    }
    let finalize = run(&context, &game, &claimed, "Action::FinalizeStalemate", game.split(), game.claim_window, None);
    assert_eq!(finalize, Outcome::Accepted);
}
