//! The game covenant on a regtest node: a short game broadcast move by move,
//! each player signing their own actions and paying their own fees.

use chess_simplex::game::{Game, GameState, Phase, START, move_action, refute_action};
use simplex::elements::{Script, TestContext, Utxo};

/// The starting position after 1. e4.
const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
/// After 1. e4 e5.
const AFTER_E5: &str = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 1";
/// Black to move and stalemated.
const STALEMATE: &str = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";
/// Black to move, not in check, with legal moves (h8g8 and h8h7).
const NOT_STALEMATE: &str = "7k/8/5K2/8/8/8/8/8 b - - 0 1";

/// The unspent outputs paying `script`.
fn utxos_at(context: &TestContext, script: &Script) -> anyhow::Result<Vec<Utxo>> {
    Ok(context.get_default_provider().fetch_scripthash_utxos(script)?)
}

/// The game output committing to `state`.
fn game_utxo(context: &TestContext, game: &Game, state: &GameState) -> anyhow::Result<Utxo> {
    utxos_at(context, &game.game_script(state))?
        .into_iter()
        .next()
        .ok_or_else(|| anyhow::anyhow!("no game output committing to {state:?}"))
}

/// A game between two funded wallets, with a game output holding the pool
/// and committing to `state`, funded by the default wallet.
fn new_game(context: &TestContext, state: &GameState) -> anyhow::Result<Game> {
    let game = Game::with_wallets(
        context.random_wallet(),
        context.random_wallet(),
        context.random_wallet(),
        *context.get_network(),
    );
    let funder = context.get_default_wallet();
    for wallet in [&game.white, &game.black] {
        funder.send(wallet.get_address().script_pubkey(), 200_000)?.wait()?;
    }
    funder.send(game.game_script(state), game.pool())?.wait()?;
    Ok(game)
}

/// Panics unless an output paying exactly `amount` to `script` exists.
fn assert_paid(context: &TestContext, script: &Script, amount: u64) -> anyhow::Result<()> {
    let paid = utxos_at(context, script)?
        .iter()
        .any(|utxo| utxo.amount().is_ok_and(|value| value == amount));
    assert!(paid, "a payout of {amount} should have arrived");
    Ok(())
}

/// Mines until `blocks` blocks have been added after the current tip.
fn mine(context: &TestContext, blocks: u16) -> anyhow::Result<()> {
    let tip = context.get_default_provider().fetch_tip_height()?;
    context.get_network_utils().mine_until_height(u64::from(tip) + u64::from(blocks))?;
    Ok(())
}

/// 1. e4 e5, with Black offering a draw, which White accepts.
#[simplex::test]
fn game_draw_on_regtest(context: TestContext) -> anyhow::Result<()> {
    let start = GameState::new(START, Phase::Playing);
    let game = new_game(&context, &start)?;

    let after_e4 = GameState::new(AFTER_E4, Phase::Playing);
    let dt = game.draft(
        &start,
        game_utxo(&context, &game, &start)?,
        &move_action("e2e4", false),
        vec![game.game_output(&after_e4)],
        None,
        true,
    );
    game.white.broadcast(&dt)?.wait()?;

    let offered = GameState::new(AFTER_E5, Phase::DrawOffered);
    let dt = game.draft(
        &after_e4,
        game_utxo(&context, &game, &after_e4)?,
        &move_action("e7e5", true),
        vec![game.game_output(&offered)],
        None,
        true,
    );
    game.black.broadcast(&dt)?.wait()?;

    let dt = game.draft(&offered, game_utxo(&context, &game, &offered)?, "Action::AcceptDraw", game.split(), None, true);
    game.white.broadcast(&dt)?.wait()?;

    // Each player received their stake back.
    assert_paid(&context, &game.white_payout, game.stake)?;
    assert_paid(&context, &game.black_payout, game.stake)
}

/// Black resigns before moving, and White takes the pool.
#[simplex::test]
fn game_resignation_on_regtest(context: TestContext) -> anyhow::Result<()> {
    let start = GameState::new(START, Phase::Playing);
    let game = new_game(&context, &start)?;
    let utxo = game_utxo(&context, &game, &start)?;
    let dt = game.draft(&start, utxo, "Action::Resign(Color::Black)", vec![game.white_wins()], None, true);
    game.black.broadcast(&dt)?.wait()?;
    assert_paid(&context, &game.white_payout, game.pool())
}

/// White never moves. The node refuses a timeout claim until the move
/// timeout has passed, and then Black takes the pool.
#[simplex::test]
fn game_timeout_on_regtest(context: TestContext) -> anyhow::Result<()> {
    let start = GameState::new(START, Phase::Playing);
    let game = new_game(&context, &start)?;
    let utxo = game_utxo(&context, &game, &start)?;
    let timeout = |utxo| game.draft(&start, utxo, "Action::Timeout", vec![game.black_wins()], Some(game.move_timeout), true);

    assert!(
        game.black.broadcast(&timeout(utxo.clone())).is_err(),
        "the node should refuse a timeout before the game output is old enough"
    );
    mine(&context, game.move_timeout)?;
    game.black.broadcast(&timeout(utxo))?.wait()?;
    assert_paid(&context, &game.black_payout, game.pool())
}

/// Black claims stalemate, nobody refutes it within the window, and the pool
/// is split.
#[simplex::test]
fn game_stalemate_on_regtest(context: TestContext) -> anyhow::Result<()> {
    let position = GameState::new(STALEMATE, Phase::Playing);
    let claimed = GameState::new(STALEMATE, Phase::StalemateClaimed);
    let game = new_game(&context, &position)?;

    let utxo = game_utxo(&context, &game, &position)?;
    let dt = game.draft(&position, utxo, "Action::ClaimStalemate", vec![game.game_output(&claimed)], None, true);
    game.black.broadcast(&dt)?.wait()?;

    mine(&context, game.claim_window)?;
    let utxo = game_utxo(&context, &game, &claimed)?;
    let dt = game.draft(&claimed, utxo, "Action::FinalizeStalemate", game.split(), Some(game.claim_window), true);
    game.white.broadcast(&dt)?.wait()?;
    assert_paid(&context, &game.white_payout, game.stake)?;
    assert_paid(&context, &game.black_payout, game.stake)
}

/// Black claims stalemate falsely, White refutes the claim with one of
/// Black's legal moves, and White takes the pool.
#[simplex::test]
fn game_refutation_on_regtest(context: TestContext) -> anyhow::Result<()> {
    let position = GameState::new(NOT_STALEMATE, Phase::Playing);
    let claimed = GameState::new(NOT_STALEMATE, Phase::StalemateClaimed);
    let game = new_game(&context, &position)?;

    let utxo = game_utxo(&context, &game, &position)?;
    let dt = game.draft(&position, utxo, "Action::ClaimStalemate", vec![game.game_output(&claimed)], None, true);
    game.black.broadcast(&dt)?.wait()?;

    let utxo = game_utxo(&context, &game, &claimed)?;
    let dt = game.draft(&claimed, utxo, &refute_action("h8g8"), vec![game.white_wins()], None, true);
    game.white.broadcast(&dt)?.wait()?;
    assert_paid(&context, &game.white_payout, game.pool())
}
