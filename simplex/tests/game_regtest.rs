//! The game covenant on a regtest node: a short game broadcast move by move,
//! each player signing their own actions and paying their own fees.

use chess_simplex::game::{Game, GameState, Phase, START, move_action, refute_action};
use std::fs::OpenOptions;
use std::io::Write;

use simplex::elements::{Script, TestContext, TxReceipt, Utxo};
use simplex::simplicityhl::elements::encode::serialize_hex;

/// The starting position after 1. e4.
const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1";
/// After 1. e4 e5.
const AFTER_E5: &str = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 1";
/// A whole game, with an en passant capture, a capture that promotes,
/// castling, and checkmate: each move and the position after it, as the
/// covenant commits to it (an en passant target after every two-square
/// push, and the halfmove clock carried unchanged).
const MINIATURE: &[(&str, &str)] = &[
    ("e2e4", "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"), // e4
    ("a7a6", "rnbqkbnr/1ppppppp/p7/8/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 1"), // a6
    ("e4e5", "rnbqkbnr/1ppppppp/p7/4P3/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"), // e5
    ("d7d5", "rnbqkbnr/1pp1pppp/p7/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 1"), // d5
    ("e5d6", "rnbqkbnr/1pp1pppp/p2P4/8/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"), // exd6
    ("g8f6", "rnbqkb1r/1pp1pppp/p2P1n2/8/8/8/PPPP1PPP/RNBQKBNR w KQkq - 0 1"), // Nf6
    ("d6c7", "rnbqkb1r/1pP1pppp/p4n2/8/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"), // dxc7
    ("d8d6", "rnb1kb1r/1pP1pppp/p2q1n2/8/8/8/PPPP1PPP/RNBQKBNR w KQkq - 0 1"), // Qd6
    ("c7b8q", "rQb1kb1r/1p2pppp/p2q1n2/8/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"), // cxb8=Q
    ("a8b8", "1rb1kb1r/1p2pppp/p2q1n2/8/8/8/PPPP1PPP/RNBQKBNR w KQk - 0 1"), // Rxb8
    ("g1f3", "1rb1kb1r/1p2pppp/p2q1n2/8/8/5N2/PPPP1PPP/RNBQKB1R b KQk - 0 1"), // Nf3
    ("c8g4", "1r2kb1r/1p2pppp/p2q1n2/8/6b1/5N2/PPPP1PPP/RNBQKB1R w KQk - 0 1"), // Bg4
    ("f1c4", "1r2kb1r/1p2pppp/p2q1n2/8/2B3b1/5N2/PPPP1PPP/RNBQK2R b KQk - 0 1"), // Bc4
    ("h7h6", "1r2kb1r/1p2ppp1/p2q1n1p/8/2B3b1/5N2/PPPP1PPP/RNBQK2R w KQk - 0 1"), // h6
    ("e1g1", "1r2kb1r/1p2ppp1/p2q1n1p/8/2B3b1/5N2/PPPP1PPP/RNBQ1RK1 b k - 0 1"), // O-O
    ("h8g8", "1r2kbr1/1p2ppp1/p2q1n1p/8/2B3b1/5N2/PPPP1PPP/RNBQ1RK1 w - - 0 1"), // Rg8
    ("f3e5", "1r2kbr1/1p2ppp1/p2q1n1p/4N3/2B3b1/8/PPPP1PPP/RNBQ1RK1 b - - 0 1"), // Ne5
    ("b8d8", "3rkbr1/1p2ppp1/p2q1n1p/4N3/2B3b1/8/PPPP1PPP/RNBQ1RK1 w - - 0 1"), // Rd8
    ("c4f7", "3rkbr1/1p2pBp1/p2q1n1p/4N3/6b1/8/PPPP1PPP/RNBQ1RK1 b - - 0 1"), // Bxf7#
];
/// Black to move and stalemated.
const STALEMATE: &str = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";
/// Black to move, not in check, with legal moves (h8g8 and h8h7).
const NOT_STALEMATE: &str = "7k/8/5K2/8/8/8/8/8 b - - 0 1";

/// Waits for a broadcast transaction to confirm. If `CHESS_TX_LOG` is set to
/// a file path, appends a tab-separated row to it: `label`, the txid, the
/// transaction's weight, and the transaction in hex.
fn confirm(context: &TestContext, receipt: TxReceipt<'_>, label: &str) -> anyhow::Result<()> {
    receipt.wait()?;
    let txid = receipt.txid();
    if let Some(path) = std::env::var_os("CHESS_TX_LOG") {
        let tx = context.get_default_provider().fetch_transaction(&txid)?;
        let row = format!("{label}\t{txid}\t{}\t{}\n", tx.weight(), serialize_hex(&tx));
        // One write per row, so rows from different tests don't interleave.
        OpenOptions::new().create(true).append(true).open(path)?.write_all(row.as_bytes())?;
    }
    Ok(())
}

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

/// A game between two wallets, each funded by the default wallet to pay
/// fees.
fn new_game(context: &TestContext) -> anyhow::Result<Game> {
    let game = Game::with_wallets(
        context.random_wallet(),
        context.random_wallet(),
        context.random_wallet(),
        *context.get_network(),
    );
    for wallet in [&game.white, &game.black] {
        confirm(context, context.get_default_wallet().send(wallet.get_address().script_pubkey(), 200_000)?, "fund a player")?;
    }
    Ok(game)
}

/// Funds a game output committing to `state` from the default wallet.
fn fund(context: &TestContext, game: &Game, state: &GameState) -> anyhow::Result<()> {
    confirm(context, context.get_default_wallet().send(game.game_script(state), game.held(state))?, "fund the game")?;
    Ok(())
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
    let game = new_game(&context)?;
    let start = game.state(START, Phase::Playing);
    fund(&context, &game, &start)?;

    let after_e4 = game.state(AFTER_E4, Phase::Playing);
    let dt = game.draft(
        &start,
        game_utxo(&context, &game, &start)?,
        &move_action("e2e4", false),
        vec![game.game_output(&after_e4)],
        None,
        true,
    );
    confirm(&context, game.white.broadcast(&dt)?, "draw: 1. e4")?;

    let offered = game.state(AFTER_E5, Phase::DrawOffered);
    let dt = game.draft(
        &after_e4,
        game_utxo(&context, &game, &after_e4)?,
        &move_action("e7e5", true),
        vec![game.game_output(&offered)],
        None,
        true,
    );
    confirm(&context, game.black.broadcast(&dt)?, "draw: 1... e5, offering a draw")?;

    let dt = game.draft(&offered, game_utxo(&context, &game, &offered)?, "Action::AcceptDraw", game.split(), None, true);
    confirm(&context, game.white.broadcast(&dt)?, "draw: accept")?;

    // Each player received their stake back.
    assert_paid(&context, &game.white_payout, game.stake)?;
    assert_paid(&context, &game.black_payout, game.stake)
}

/// Black resigns before moving, and White takes the pool.
#[simplex::test]
fn game_resignation_on_regtest(context: TestContext) -> anyhow::Result<()> {
    let game = new_game(&context)?;
    let start = game.state(START, Phase::Playing);
    fund(&context, &game, &start)?;
    let utxo = game_utxo(&context, &game, &start)?;
    let dt = game.draft(&start, utxo, "Action::Resign(Color::Black)", vec![game.white_wins()], None, true);
    confirm(&context, game.black.broadcast(&dt)?, "resignation: Black resigns")?;
    assert_paid(&context, &game.white_payout, game.pool())
}

/// White never moves. The node refuses a timeout claim until the move
/// timeout has passed, and then Black takes the pool.
#[simplex::test]
fn game_timeout_on_regtest(context: TestContext) -> anyhow::Result<()> {
    let game = new_game(&context)?;
    let start = game.state(START, Phase::Playing);
    fund(&context, &game, &start)?;
    let utxo = game_utxo(&context, &game, &start)?;
    let timeout = |utxo| game.draft(&start, utxo, "Action::Timeout", vec![game.black_wins()], Some(game.move_timeout), true);

    assert!(
        game.black.broadcast(&timeout(utxo.clone())).is_err(),
        "the node should refuse a timeout before the game output is old enough"
    );
    mine(&context, game.move_timeout)?;
    confirm(&context, game.black.broadcast(&timeout(utxo))?, "timeout: claim")?;
    assert_paid(&context, &game.black_payout, game.pool())
}

/// Black claims stalemate, nobody refutes it within the window, and the pool
/// is split.
#[simplex::test]
fn game_stalemate_on_regtest(context: TestContext) -> anyhow::Result<()> {
    let game = new_game(&context)?;
    let position = game.state(STALEMATE, Phase::Playing);
    let claimed = game.state(STALEMATE, Phase::StalemateClaimed);
    fund(&context, &game, &position)?;

    let utxo = game_utxo(&context, &game, &position)?;
    let dt = game.draft(&position, utxo, "Action::ClaimStalemate", vec![game.game_output(&claimed)], None, true);
    confirm(&context, game.black.broadcast(&dt)?, "stalemate: claim")?;

    mine(&context, game.claim_window)?;
    let utxo = game_utxo(&context, &game, &claimed)?;
    let dt = game.draft(&claimed, utxo, "Action::FinalizeStalemate", game.split(), Some(game.claim_window), true);
    confirm(&context, game.white.broadcast(&dt)?, "stalemate: finalize")?;
    assert_paid(&context, &game.white_payout, game.stake)?;
    assert_paid(&context, &game.black_payout, game.stake)
}

/// Black claims stalemate falsely, White refutes the claim with one of
/// Black's legal moves, and White takes the pool.
#[simplex::test]
fn game_refutation_on_regtest(context: TestContext) -> anyhow::Result<()> {
    let game = new_game(&context)?;
    let position = game.state(NOT_STALEMATE, Phase::Playing);
    let claimed = game.state(NOT_STALEMATE, Phase::StalemateClaimed);
    fund(&context, &game, &position)?;

    let utxo = game_utxo(&context, &game, &position)?;
    let dt = game.draft(&position, utxo, "Action::ClaimStalemate", vec![game.game_output(&claimed)], None, true);
    confirm(&context, game.black.broadcast(&dt)?, "refutation: false claim")?;

    let utxo = game_utxo(&context, &game, &claimed)?;
    let dt = game.draft(&claimed, utxo, &refute_action("h8g8"), vec![game.white_wins()], None, true);
    confirm(&context, game.white.broadcast(&dt)?, "refutation: refute")?;
    assert_paid(&context, &game.white_payout, game.pool())
}

/// White opens a challenge, Black joins it, White plays 1. e4 and Black
/// resigns.
#[simplex::test]
fn game_challenge_on_regtest(context: TestContext) -> anyhow::Result<()> {
    let game = new_game(&context)?;
    let challenge = game.challenge(START);
    confirm(&context, game.white.send(game.game_script(&challenge), game.stake)?, "challenge: open")?;

    // Black's wallet adds the second stake and the fee.
    let start = game.state(START, Phase::Playing);
    let utxo = game_utxo(&context, &game, &challenge)?;
    let dt = game.draft(&challenge, utxo, &game.join_action(), vec![game.game_output(&start)], None, true);
    confirm(&context, game.black.broadcast(&dt)?, "challenge: Black joins")?;

    let after_e4 = game.state(AFTER_E4, Phase::Playing);
    let utxo = game_utxo(&context, &game, &start)?;
    let dt = game.draft(&start, utxo, &move_action("e2e4", false), vec![game.game_output(&after_e4)], None, true);
    confirm(&context, game.white.broadcast(&dt)?, "challenge: 1. e4")?;

    let utxo = game_utxo(&context, &game, &after_e4)?;
    let dt = game.draft(&after_e4, utxo, "Action::Resign(Color::Black)", vec![game.white_wins()], None, true);
    confirm(&context, game.black.broadcast(&dt)?, "challenge: Black resigns")?;
    assert_paid(&context, &game.white_payout, game.pool())
}

/// White opens a challenge and cancels it before anyone joins.
#[simplex::test]
fn game_canceled_challenge_on_regtest(context: TestContext) -> anyhow::Result<()> {
    let game = new_game(&context)?;
    let challenge = game.challenge(START);
    confirm(&context, game.white.send(game.game_script(&challenge), game.stake)?, "canceled challenge: open")?;

    let utxo = game_utxo(&context, &game, &challenge)?;
    let refund = vec![game.output(game.white_payout.clone(), game.stake)];
    let dt = game.draft(&challenge, utxo, "Action::Cancel", refund, None, true);
    confirm(&context, game.white.broadcast(&dt)?, "canceled challenge: cancel")?;
    assert_paid(&context, &game.white_payout, game.stake)
}

/// A whole game: White opens a challenge, Black joins, they play the
/// MINIATURE, ending in checkmate, and once Black's move timeout has passed,
/// White takes the pool.
#[simplex::test]
fn game_to_checkmate_on_regtest(context: TestContext) -> anyhow::Result<()> {
    let game = new_game(&context)?;
    let challenge = game.challenge(START);
    confirm(&context, game.white.send(game.game_script(&challenge), game.stake)?, "checkmate game: open")?;

    let mut state = game.state(START, Phase::Playing);
    let utxo = game_utxo(&context, &game, &challenge)?;
    let dt = game.draft(&challenge, utxo, &game.join_action(), vec![game.game_output(&state)], None, true);
    confirm(&context, game.black.broadcast(&dt)?, "checkmate game: Black joins")?;

    for (ply, (uci, fen)) in MINIATURE.iter().enumerate() {
        let mover = if ply % 2 == 0 { &game.white } else { &game.black };
        let next = game.state(fen, Phase::Playing);
        let utxo = game_utxo(&context, &game, &state)?;
        let dt = game.draft(&state, utxo, &move_action(uci, false), vec![game.game_output(&next)], None, true);
        let receipt = mover.broadcast(&dt).map_err(|err| anyhow::anyhow!("move {} ({uci}): {err}", ply + 1))?;
        confirm(&context, receipt, &format!("checkmate game: move {} ({uci})", ply + 1))?;
        state = next;
    }

    // Black is mated and can't move, so Black's time runs out.
    mine(&context, game.move_timeout)?;
    let utxo = game_utxo(&context, &game, &state)?;
    let dt = game.draft(&state, utxo, "Action::Timeout", vec![game.white_wins()], Some(game.move_timeout), true);
    confirm(&context, game.white.broadcast(&dt)?, "checkmate game: timeout")?;
    assert_paid(&context, &game.white_payout, game.pool())
}
