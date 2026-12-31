//! The game covenant (`simf/game.simf`): its parameters, the state
//! commitment of a game output, and transactions that spend a game output,
//! for the tests in `tests/game*.rs`.

use std::sync::{Mutex, PoisonError};

use simplex::elements::{
    AssetId, DraftTransaction, ElementsNetwork, OutPoint, PartialInput, PartialOutput, Program, ProgramInput, Script,
    Sequence, TestContext, UnitMode, Utxo, Wallet,
};
use simplex::simplicityhl::elements::hashes::sha256;
use simplex::Outcome;
use simplex::simplicityhl::ast::ElementsJetHinter;
use simplex::simplicityhl::{Arguments, TemplateAst, UnresolvedValues, UnstableFeatures};
use simplex::transaction::ProgramSignature;

use crate::fixtures::Position;
use crate::witness::ChessWitness;

/// The game covenant, with budget padding.
pub const GAME_SOURCE: &str = include_str!("../simf/game.simf");

/// `GAME_PAD_CHUNKS` in `regenerate.sh`.
pub const GAME_PAD_CHUNKS: usize = 2;

/// The standard starting position.
pub const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// The covenant's `Phase`: what the player to move may do besides moving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// An open challenge, holding White's stake, that nobody has joined.
    AwaitingOpponent,
    /// An ordinary turn.
    Playing,
    /// The player who just moved offered a draw.
    DrawOffered,
    /// The player to move claimed stalemate.
    StalemateClaimed,
}

impl Phase {
    fn byte(self) -> u8 {
        match self {
            Phase::AwaitingOpponent => 3,
            Phase::Playing => 0,
            Phase::DrawOffered => 1,
            Phase::StalemateClaimed => 2,
        }
    }

    fn syntax(self) -> &'static str {
        match self {
            Phase::AwaitingOpponent => "Phase::AwaitingOpponent",
            Phase::Playing => "Phase::Playing",
            Phase::DrawOffered => "Phase::DrawOffered",
            Phase::StalemateClaimed => "Phase::StalemateClaimed",
        }
    }
}

/// The covenant's `Players`: each player's key and the hash of the script
/// each is paid to. Black's are all zeros in a challenge nobody has joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Players {
    /// White's x-only public key.
    pub white_key: [u8; 32],
    /// The SHA-256 hash of White's payout `scriptPubKey`.
    pub white_payout: [u8; 32],
    /// Black's x-only public key.
    pub black_key: [u8; 32],
    /// The SHA-256 hash of Black's payout `scriptPubKey`.
    pub black_payout: [u8; 32],
}

impl Players {
    fn syntax(&self) -> String {
        format!(
            "({}, {}, {}, {})",
            hex(&self.white_key),
            hex(&self.white_payout),
            hex(&self.black_key),
            hex(&self.black_payout)
        )
    }
}

/// A position, phase and players: what a game output commits to.
#[derive(Clone, Debug)]
pub struct GameState {
    /// The position.
    pub position: Position,
    /// The phase.
    pub phase: Phase,
    /// The players.
    pub players: Players,
}

impl GameState {
    /// The hash a game output commits to, as `state_hash` in
    /// `covenant.simf` computes it.
    #[must_use]
    pub fn hash(&self) -> [u8; 32] {
        let p = &self.position;
        let mut bytes = vec![0u8; 64];
        for &((rank, file), color, kind) in &p.pieces {
            let ordinal = match kind {
                "Pawn" => 0,
                "Knight" => 1,
                "Bishop" => 2,
                "Rook" => 3,
                "Queen" => 4,
                "King" => 5,
                _ => unreachable!("Position only holds the six piece types"),
            };
            let base = if color == "White" { 1 } else { 9 };
            bytes[usize::from(rank) * 8 + usize::from(file)] = base + ordinal;
        }
        bytes.push(u8::from(p.side_to_move == "Black"));
        bytes.extend([p.rights.0, p.rights.1, p.rights.2, p.rights.3].map(u8::from));
        let (rank, file) = p.en_passant.unwrap_or((0, 0));
        bytes.extend([u8::from(p.en_passant.is_some()), rank, file]);
        bytes.push(p.halfmove_clock);
        bytes.push(self.phase.byte());
        let players = &self.players;
        for field in [players.white_key, players.white_payout, players.black_key, players.black_payout] {
            bytes.extend(field);
        }
        sha256::Hash::hash(&bytes).to_byte_array()
    }
}

/// The per-game parameters, and the players' wallets.
pub struct Game {
    /// White's wallet, whose key signs White's actions.
    pub white: Wallet,
    /// Black's wallet, whose key signs Black's actions.
    pub black: Wallet,
    /// A wallet belonging to neither player, which signs the spends that
    /// need no player's signature.
    pub stranger: Wallet,
    /// White's payout script: White's wallet address.
    pub white_payout: Script,
    /// Black's payout script: Black's wallet address.
    pub black_payout: Script,
    /// The pool's asset.
    pub asset: AssetId,
    /// Each player's stake.
    pub stake: u64,
    /// `MOVE_TIMEOUT`, in blocks.
    pub move_timeout: u16,
    /// `CLAIM_WINDOW`, in blocks.
    pub claim_window: u16,
    network: ElementsNetwork,
    program: Program,
}

fn hex(bytes: &[u8]) -> String {
    let digits: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("0x{digits}")
}

fn script_hash(script: &Script) -> [u8; 32] {
    sha256::Hash::hash(script.as_bytes()).to_byte_array()
}

/// Compiles the covenant with `arguments`, once per process for each set of
/// arguments.
fn compile_game(arguments: &[(&str, String)]) -> Program {
    static COMPILED: Mutex<Vec<(String, Program)>> = Mutex::new(Vec::new());

    let key = format!("{arguments:?}");
    let mut compiled = COMPILED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, program)) = compiled.iter().find(|(k, _)| *k == key) {
        return program.clone();
    }
    // The parameters' types come from the uninstantiated program, since
    // compiling it needs the arguments.
    let template = TemplateAst::new_with_unstable(GAME_SOURCE, &UnstableFeatures::all(), Box::new(ElementsJetHinter::new()))
        .unwrap_or_else(|err| panic!("the covenant should parse:\n{}", err.render_to_string()));
    let parameters = template.parameters();
    let map: std::collections::HashMap<&str, &String> = arguments.iter().map(|(k, v)| (*k, v)).collect();
    let json = serde_json::to_string(&map).expect("a map of strings serializes");
    let unresolved: UnresolvedValues = serde_json::from_str(&json).expect("arguments should parse");
    let resolved: Arguments = unresolved
        .resolve(parameters)
        .unwrap_or_else(|err| panic!("arguments should match the covenant's parameters: {err}"));
    let program = Program::new(GAME_SOURCE, resolved);
    if let Err(err) = program.load() {
        panic!("the covenant should compile: {err}");
    }
    compiled.push((key, program.clone()));
    program
}

impl Game {
    /// A game between fresh wallets, for unit tests.
    #[must_use]
    pub fn new(context: &TestContext<UnitMode>) -> Self {
        let (white, black, stranger) = (context.random_wallet(), context.random_wallet(), context.random_wallet());
        Self::with_wallets(white, black, stranger, *context.get_network())
    }

    /// A game between `white` and `black`, each paid out to its wallet's
    /// address, staking 50,000 of `network`'s policy asset each, with a
    /// 144-block move timeout and a 72-block stalemate challenge window.
    #[must_use]
    pub fn with_wallets(white: Wallet, black: Wallet, stranger: Wallet, network: ElementsNetwork) -> Self {
        let white_payout = white.get_address().script_pubkey();
        let black_payout = black.get_address().script_pubkey();
        let asset = network.policy_asset();
        let (stake, move_timeout, claim_window) = (50_000, 144, 72);
        let arguments = [
            ("POOL_ASSET", hex(&asset.to_byte_array())),
            ("STAKE", stake.to_string()),
            ("MOVE_TIMEOUT", move_timeout.to_string()),
            ("CLAIM_WINDOW", claim_window.to_string()),
        ];
        let program = compile_game(&arguments);
        Self {
            white,
            black,
            stranger,
            white_payout,
            black_payout,
            asset,
            stake,
            move_timeout,
            claim_window,
            network,
            program,
        }
    }

    /// The pool: both stakes.
    #[must_use]
    pub fn pool(&self) -> u64 {
        2 * self.stake
    }

    /// Both players, as the wallets' keys and addresses.
    #[must_use]
    pub fn players(&self) -> Players {
        Players {
            white_key: self.white.get_schnorr_public_key().serialize(),
            white_payout: script_hash(&self.white_payout),
            black_key: self.black.get_schnorr_public_key().serialize(),
            black_payout: script_hash(&self.black_payout),
        }
    }

    /// The position in `fen`, in `phase`, with both players.
    ///
    /// # Panics
    /// If the FEN is malformed.
    #[must_use]
    pub fn state(&self, fen: &str, phase: Phase) -> GameState {
        let position = Position::parse(fen).unwrap_or_else(|err| panic!("{err}"));
        GameState { position, phase, players: self.players() }
    }

    /// White's open challenge at the position in `fen`, which nobody has joined.
    ///
    /// # Panics
    /// If the FEN is malformed.
    #[must_use]
    pub fn challenge(&self, fen: &str) -> GameState {
        let mut state = self.state(fen, Phase::AwaitingOpponent);
        state.players.black_key = [0; 32];
        state.players.black_payout = [0; 32];
        state
    }

    /// What a game output committing to `state` holds: White's stake while
    /// awaiting an opponent, and the pool after that.
    #[must_use]
    pub fn held(&self, state: &GameState) -> u64 {
        match state.phase {
            Phase::AwaitingOpponent => self.stake,
            Phase::Playing | Phase::DrawOffered | Phase::StalemateClaimed => self.pool(),
        }
    }

    /// An `Action::Join` value: Black joins with Black's wallet key and address.
    #[must_use]
    pub fn join_action(&self) -> String {
        let players = self.players();
        format!("Action::Join({}, {})", hex(&players.black_key), hex(&players.black_payout))
    }

    /// The covenant committing to `state`, whose address is the game output's.
    #[must_use]
    pub fn program_at(&self, state: &GameState) -> Program {
        let mut program = self.program.clone().with_storage_capacity(1);
        program.set_storage_at(0, state.hash().to_vec());
        program
    }

    /// An output paying `amount` of the pool asset to `script`.
    #[must_use]
    pub fn output(&self, script: Script, amount: u64) -> PartialOutput {
        PartialOutput::new(script, amount, self.asset)
    }

    /// The next game output, committing to `state` and holding what its
    /// phase requires.
    #[must_use]
    pub fn game_output(&self, state: &GameState) -> PartialOutput {
        self.output(self.game_script(state), self.held(state))
    }

    /// The script of the game output committing to `state`.
    #[must_use]
    pub fn game_script(&self, state: &GameState) -> Script {
        self.program_at(state).get_script_pubkey(&self.network)
    }

    /// The output paying the whole pool to White.
    #[must_use]
    pub fn white_wins(&self) -> PartialOutput {
        self.output(self.white_payout.clone(), self.pool())
    }

    /// The output paying the whole pool to Black.
    #[must_use]
    pub fn black_wins(&self) -> PartialOutput {
        self.output(self.black_payout.clone(), self.pool())
    }

    /// The two outputs splitting the pool.
    #[must_use]
    pub fn split(&self) -> Vec<PartialOutput> {
        vec![
            self.output(self.white_payout.clone(), self.stake),
            self.output(self.black_payout.clone(), self.stake),
        ]
    }

    /// A transaction spending `utxo`, the game output committing to
    /// `state`, as its first input, with `action` (an `Action` value) and
    /// `outputs`. With an `age`, the input's sequence is a relative lock of
    /// that many blocks. If `signed`, the wallet that completes or runs the
    /// transaction puts its signature into `SIGNATURE`; otherwise
    /// `SIGNATURE` stays all zeros.
    ///
    /// # Panics
    /// If the covenant doesn't compile.
    #[must_use]
    pub fn draft(
        &self,
        state: &GameState,
        utxo: Utxo,
        action: &str,
        outputs: Vec<PartialOutput>,
        age: Option<u16>,
        signed: bool,
    ) -> DraftTransaction {
        let program = self.program_at(state);
        let witness = ChessWitness::new(&program)
            .unwrap_or_else(|err| panic!("the covenant should declare its witness types: {err}"))
            .set("STATE", state.position.game_state())
            .set("PHASE", state.phase.syntax())
            .set("PLAYERS", state.players.syntax())
            .set("ACTION", action)
            .set("SIGNATURE", hex(&[0; 64]))
            .with_padding_chunks(GAME_PAD_CHUNKS);
        let mut input = PartialInput::new(utxo);
        if let Some(age) = age {
            input = input.with_sequence(Sequence::from_height(age));
        }

        let mut dt = DraftTransaction::new();
        dt.add_program_input(
            input,
            ProgramInput::new(Box::new(program), witness),
            signed.then(|| ProgramSignature::new("SIGNATURE")),
        );
        for output in outputs {
            dt.add_output(output);
        }
        dt
    }

    /// Runs a spend of the game output committing to `state`, without a
    /// node, with its sequence set to a relative lock of `age` blocks. The
    /// `signer`'s signature over the transaction goes into `SIGNATURE`;
    /// without one, the stranger signs.
    ///
    /// # Errors
    /// If the test setup is broken, not if the program rejects the spend.
    pub fn run(
        &self,
        context: &TestContext<UnitMode>,
        state: &GameState,
        action: &str,
        outputs: Vec<PartialOutput>,
        age: u16,
        signer: Option<&Wallet>,
    ) -> anyhow::Result<Outcome> {
        let utxo = Utxo::explicit(OutPoint::default(), self.game_script(state), self.held(state), self.asset);
        let dt = self.draft(state, utxo, action, outputs, Some(age), true);
        let outcome = context.run_in_signed_by(&dt, 0, signer.unwrap_or(&self.stranger));
        outcome.map_err(|err| anyhow::anyhow!("{err}"))
    }
}

/// An `Action::Move` value from a UCI move.
///
/// # Panics
/// If the move is malformed.
#[must_use]
pub fn move_action(uci: &str, offers_draw: bool) -> String {
    let (from, to, promotion) = crate::fixtures::parse_uci(uci).unwrap_or_else(|err| panic!("{err}"));
    format!("Action::Move({}, {})", move_fields(from, to, promotion), offers_draw)
}

/// An `Action::RefuteStalemate` value from a UCI move.
///
/// # Panics
/// If the move is malformed.
#[must_use]
pub fn refute_action(uci: &str) -> String {
    let (from, to, promotion) = crate::fixtures::parse_uci(uci).unwrap_or_else(|err| panic!("{err}"));
    format!("Action::RefuteStalemate({})", move_fields(from, to, promotion))
}

fn move_fields(from: (u8, u8), to: (u8, u8), promotion: Option<&str>) -> String {
    let promotion = promotion.map_or_else(|| "None".to_string(), |p| format!("Some(PieceType::{p})"));
    format!("({}, {}), ({}, {}), {promotion}", from.0, from.1, to.0, to.1)
}
