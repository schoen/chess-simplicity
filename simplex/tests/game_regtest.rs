//! The game covenant on a regtest node: a short game broadcast move by move,
//! each player signing their own actions and paying their own fees.

use chess_simplex::game::{Game, GameState, Phase, START, move_action};
use simplex::elements::{Script, TestContext, Utxo};

/// The starting position after 1. e4.
const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
/// After 1. e4 e5.
const AFTER_E5: &str = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 1";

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

/// 1. e4 e5, with Black offering a draw, which White accepts.
#[simplex::test]
fn game_draw_on_regtest(context: TestContext) -> anyhow::Result<()> {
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

    // Setup: the game output holding the pool, committing to the start.
    let start = GameState::new(START, Phase::Playing);
    funder.send(game.game_script(&start), game.pool())?.wait()?;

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
    for payout in [&game.white_payout, &game.black_payout] {
        let paid = utxos_at(&context, payout)?
            .iter()
            .any(|utxo| utxo.amount().is_ok_and(|amount| amount == game.stake));
        assert!(paid, "a payout of {} should have arrived", game.stake);
    }
    Ok(())
}
