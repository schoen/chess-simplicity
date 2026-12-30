//! The two generated chess programs, compiled directly from their source,
//! and a harness for spending them on the test network.
//!
//! The programs declare `enum` types. `simplex build` can't process them yet:
//! flattening a program moves its enum declarations into a generated module,
//! where they no longer parse, and the witness-struct generator has no case for
//! enum types. `Program::new` compiles the source as written, with SimplicityHL's
//! unstable features (including enums) enabled, so these programs don't go
//! through `simplex build` at all.

use std::sync::{Mutex, PoisonError};

use simplex::elements::{DraftTransaction, PartialInput, Program, ProgramInput, TestContext};
use simplex::program::ProgramError;
use simplex::simplicityhl::simplicity::bit_machine::ExecutionError;
use simplex::simplicityhl::{Arguments, WitnessValues};
use simplex::wallet::WalletError;

/// Move-sequence program: a `GameState` plus a `List<Move, 8>`.
pub const CHESS_SOURCE: &str = include_str!("../simf/chess.simf");

/// Stalemate-claim program: a `Board` plus the side to move.
pub const CHESS_STALEMATE_SOURCE: &str = include_str!("../simf/chess_stalemate.simf");

/// `CHESS_SOURCE` without the budget padding, for measuring the chess logic's
/// own cost (see [`crate::cost`]). Never broadcast.
pub const CHESS_UNPADDED_SOURCE: &str = include_str!("../simf/chess_unpadded.simf");

/// `CHESS_STALEMATE_SOURCE` without the budget padding, for measuring the
/// chess logic's own cost (see [`crate::cost`]). Never broadcast.
pub const CHESS_STALEMATE_UNPADDED_SOURCE: &str = include_str!("../simf/chess_stalemate_unpadded.simf");

/// Amount locked in each program output before it is spent.
const FUNDING_SATS: u64 = 50_000;

/// Compiles `source` once per process.
///
/// # Panics
/// If the source doesn't compile, so that a compilation error can't be mistaken
/// for a program rejecting its witness.
#[must_use]
pub fn compile(source: &'static str) -> Program {
    // Clones of a `Program` share its compiled form, and setting the taproot key
    // keeps it, so each source compiles once however many tests load it.
    static COMPILED: Mutex<Vec<(&'static str, Program)>> = Mutex::new(Vec::new());

    let mut compiled = COMPILED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, program)) = compiled.iter().find(|(s, _)| std::ptr::eq(*s, source)) {
        return program.clone();
    }
    let program = Program::new(source, Arguments::default());
    if let Err(err) = program.load() {
        panic!("program should compile: {err}");
    }
    compiled.push((source, program.clone()));
    program
}

/// Compiles `source` once per process, with the default signer's key as the
/// taproot internal key.
///
/// # Panics
/// If the source doesn't compile.
#[must_use]
pub fn load_program(context: &TestContext, source: &'static str) -> Program {
    compile(source).with_taproot_pubkey(context.get_default_wallet().get_schnorr_public_key())
}

/// Funds a fresh output locked by `program`, then spends it with `witness`.
///
/// # Errors
/// Any error from funding, satisfying, pruning, executing or broadcasting.
pub fn try_spend(context: &TestContext, program: &Program, witness: impl Into<WitnessValues>) -> anyhow::Result<()> {
    let wallet = context.get_default_wallet();
    let provider = context.get_default_provider();
    let script = program.get_script_pubkey(context.get_network());

    wallet.send(script.clone(), FUNDING_SATS)?.wait()?;
    let utxos = provider.fetch_scripthash_utxos(&script)?;
    let utxo = utxos.first().ok_or_else(|| anyhow::anyhow!("funding output not found"))?.clone();

    let mut dt = DraftTransaction::new();
    dt.add_program_input(
        PartialInput::new(utxo),
        ProgramInput::new(Box::new(program.clone()), witness),
        None,
    );

    wallet.broadcast(&dt)?.wait()?;
    Ok(())
}

/// Whether `err` means the program itself failed on its witness while the
/// wallet ran it: a failed assertion or jet, an explicit failure, or an unwrap
/// of `None`.
///
/// Other failures, such as an insufficient budget, a witness that doesn't match
/// the declared types, or a node rejecting the transaction, return `false`, so a
/// test that expects rejection doesn't pass for the wrong reason.
#[must_use]
pub fn is_program_rejection(err: &anyhow::Error) -> bool {
    let Some(WalletError::Program(ProgramError::ProgramExecution { source, .. })) = err.downcast_ref::<WalletError>() else {
        return false;
    };
    matches!(
        source.as_ref(),
        ProgramError::Pruning(
            ExecutionError::JetFailed(_) | ExecutionError::ReachedFailNode(_) | ExecutionError::ReachedPrunedBranch(_)
        )
    )
}

/// Spends `program` with `witness` and panics unless it is accepted.
pub fn expect_accepted(context: &TestContext, program: &Program, witness: impl Into<WitnessValues>) {
    if let Err(err) = try_spend(context, program, witness) {
        panic!("expected the spend to be accepted, but it failed: {err:#}");
    }
}

/// Spends `program` with `witness` and panics unless the program rejects it.
pub fn expect_rejected(context: &TestContext, program: &Program, witness: impl Into<WitnessValues>) {
    match try_spend(context, program, witness) {
        Ok(()) => panic!("expected the program to reject the spend, but it was accepted"),
        Err(err) if is_program_rejection(&err) => {}
        Err(err) => panic!("expected the program to reject the spend, but it failed for another reason: {err:#}"),
    }
}
