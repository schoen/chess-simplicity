# Covenant design: game lifecycle, endings, and the prize pool

This note describes how `chess.simf`'s rules are meant to become a playable
game on Liquid with money at stake. Most of it isn't implemented yet, and
the questions in the last section haven't been decided.

## Two layers

- **Chess rules** (`chess.simf`): pure functions of a game state and a
  proposed action, such as `is_legal_move`, `apply_move_step` and
  `is_valid_stalemate_claim`. They don't know about players, keys, money or
  time.
- **The covenant**: the multi-transaction state machine that holds the
  prize pool, decides who may act and when, calls the rules, and pays out.
  It doesn't exist yet.

## Lifecycle

1. **Setup**, in one of two ways, both ending in a game UTXO that holds
   the prize pool and commits to the starting position and both players'
   keys and payout scripts:
   - **Joint funding,** when the players know each other: both sign one
     transaction that pays both stakes into the game UTXO. Each player
     checks that output's address before signing their own input, so the
     covenant doesn't need to check this step, much as a Lightning channel
     opens.
   - **An open challenge:** White pays one stake into an output that waits
     for an opponent, committing to White's key and payout script. Anyone
     may `Join` it by adding the second stake and naming their own key and
     payout script, which turns it into the game UTXO. Each is an ordinary
     single-signer transaction. Until someone joins, White may `Cancel` and
     take the stake back. Two joiners, or a join and a cancel, race, and
     whichever confirms first wins.
2. **Play.** Each transaction spends the game UTXO and creates the next
   one, committing to the updated state. A `Move` must be signed by the key
   of the player whose turn it is.
3. **Ending.** One of the endings below releases the pool.

The game UTXO has two kinds of spending path:

- **Script path.** The Simplicity program enforces the whole game on
  chain: moves, draw offers and acceptance, resignation, the stalemate
  claim and its refutation, and timeouts. Players who don't know each other
  and have no way to communicate off chain can play a complete game this
  way.
- **Key path (optional).** The taproot internal key aggregates both
  players' keys (for example with MuSig2), so players who can communicate
  can together sign any payout at any time: a draw offered at any moment,
  a negotiated split, or anything else they agree on. Signing with MuSig2
  takes rounds of off-chain messages, so this path is a convenience, not a
  replacement for the on-chain actions.

### Who may spend the game UTXO

Every action spends the game UTXO, and any spend invalidates a transaction
the other player was about to broadcast. If a player could act during the
opponent's turn without ending the game, a stream of such actions could
keep the opponent's moves from confirming until the opponent's time ran
out. So during play, only the player to move may spend the game UTXO,
except for actions that end the game, which can't be repeated.

Every action that doesn't end the game passes the turn: a draw offer
travels with a move, and a stalemate claim starts the opponent's window to
refute it. So a relative timelock on the game UTXO, which restarts whenever
the UTXO is spent, measures exactly the time since the current turn began.
A Simplicity program can't read the current block height; it can only
require that the coin it spends is old enough. So a timeout can become
valid after the deadline, but a move can't be required to come before it.
Once a player's time has run out, a late move and a timeout claim are both
valid, and whichever confirms first decides the game.

### State and parameters

The terms of play are compiled into the program as parameters, so every
game on the same terms uses the same program:

- the pool's asset and each player's stake;
- the move timeout and the stalemate challenge window, in blocks.

Everything else is in the committed state:

- each player's public key, which signs that player's actions, and payout
  script, as a hash of its `scriptPubKey`. They can't be parameters,
  because an open challenge learns Black's only when someone joins, and a
  program can't compute the address of a program with different
  parameters;
- the board, the side to move, castling rights, the en passant target and
  the halfmove clock;
- a phase: awaiting an opponent, playing, draw offered, or stalemate
  claimed. The game UTXO's taproot tree
holds the program as one leaf and a hidden TapData leaf containing the
hash of the state, under an unspendable internal key. A spend supplies the
state in its witness; the program checks it against the spent output's
address, applies the action, and requires the next game output's address
to commit to the new state.

Because payouts go to fixed scripts in fixed amounts, a signature matters
only for actions that express a player's choice: moving, offering or
accepting a draw, resigning, claiming stalemate, joining a challenge (to
prove the joiner holds the key they name) and canceling one. Anyone may submit a
timeout, a refutation, or the end of an unrefuted stalemate claim, since
the money can only go where the rules send it.

The game UTXO must be the transaction's first input, and the covenant
constrains the first outputs: the next game UTXO, or the payouts. Whoever
submits a transaction adds another input to pay its fee and may take
change from it.

## Endings

| Ending | How | Payout |
| --- | --- | --- |
| Checkmate | The mated player can't move, and anyone submits `Timeout` after the move timeout | Opponent takes the pool |
| Abandonment | The player to move doesn't move in time, and anyone submits `Timeout` | Opponent takes the pool |
| Stalemate | `ClaimStalemate` by the player to move, then anyone submits `FinalizeStalemate` after the window | Pool split in half |
| Refuted stalemate claim | Anyone submits `RefuteStalemate` with a legal move for the claimant | Claimant forfeits; the opponent takes the pool |
| Agreed draw | `AcceptDraw` by the player to move, while the opponent's offer stands | Pool split in half |
| Resignation | `Resign` by either player, at any time | Opponent takes the pool |
| Any agreement | Both players sign through the key path | Whatever they sign |

Checkmate doesn't need its own claim. A checkmated player can't make a
legal move, so the move timeout ends the game, and checkmate and
abandonment pay the same. A `ClaimCheckmate` would add nothing: its
refutation would be the mated player's next move, within a window about as
long as the move timeout.

### The stalemate claim

Stalemate needs a claim because its payout differs from a timeout: a
stalemated player can't move, and without a claim the timeout would give
the opponent the whole pool. The contract can't establish that a position
has no legal moves, since that would mean enumerating every move of every
piece, far beyond what one transaction can afford. So stalemate is
*claimed*, not detected:

- On their turn, instead of moving, the player to move claims stalemate.
  The claim only has to meet a cheap precondition: that player isn't in
  check (`is_valid_stalemate_claim`). This also keeps a checkmated player
  from claiming a draw.
- The claim becomes final, and the pool is split, if it isn't refuted
  within a challenge window enforced by a timelock.
- A refutation is a legal move for the claimant, checked with
  `is_legal_move` (`refutes_stalemate_claim` is exactly that). A refuted
  claimant forfeits.

This is an instance of a general pattern, described in
[claim-and-rebut.md](claim-and-rebut.md). The incentives line up because
listing legal moves is expensive on chain but trivial off chain. The opponent profits from a refutation, so the
opponent will look for one, and any move generator finds one instantly if
it exists. The chain only ever checks one move.

The forfeit deters bluffing only by a player who isn't already losing. A
player in a lost position loses nothing more by making a false claim, and
wins a draw if the opponent fails to refute it in time, which in practice
means the opponent is offline. That's the same liveness assumption every
timeout makes. A false claim also delays the game by one challenge
window.

### Draw offers

On chain, a draw offer travels with a move: the player to move makes a
`Move` that also sets an offer flag in the new state. This matches the
preferred timing in over-the-board play, where a player makes a move and
then offers a draw. On their turn, the opponent either accepts with
`AcceptDraw`, which splits the pool, or declines by moving, which clears
the flag. Ignoring the offer changes nothing, since the opponent's
deadline still applies, so nobody can be forced to answer.

Offering before moving, or during the opponent's turn, isn't available on
chain, because it would let a player spend the UTXO outside their turn.
Players who can communicate can still agree to a draw at any time on the
key path.

## What exists in the code

- **The rules** (`chess.simf`): `is_legal_move`, `apply_move_step` and the
  `GameState` representation, including castling rights and the en passant
  target; `is_valid_stalemate_claim` and `refutes_stalemate_claim`.
- **The covenant** (`covenant.simf`): the state commitment, the parameters
  above, and nine actions: `Join` and `Cancel` for open challenges, `Move`
  (with its draw-offer flag), `AcceptDraw`, `Resign`, `Timeout`,
  `ClaimStalemate`, `RefuteStalemate` and `FinalizeStalemate`. `simplex/regenerate.sh` combines it with the
  rules into `simplex/simf/game.simf`.
- **Unit tests** (`simplex/tests/game.rs`) that run each action in a
  transaction built in the test, accepted when it's valid and rejected
  when it's signed by the wrong player, made in the wrong phase, committed
  to the wrong next state, paid to the wrong script or amount, or made
  before its timelock.
- **Regtest tests** (`simplex/tests/game_regtest.rs`) that broadcast every
  kind of ending on a regtest node: an agreed draw after 1. e4 e5,
  resignation, a timeout (which the node refuses until the move timeout
  has passed), an unrefuted stalemate claim, and a refuted one, plus a game
  started from an open challenge and a canceled challenge. One test plays a
  whole game from an open challenge to checkmate, including an en passant
  capture, a capture that promotes and castling, and then collects the
  pool by timeout. Each
  player signs and pays the fees for their own actions.
- `halfmove_clock` in `GameState`, carried through unchanged.

## Not yet done

- **Joint funding.** No code builds a transaction funded by both players;
  the tests fund such game outputs from one wallet.
- **The key path** (see the open questions).

## Open questions

- **Timeout lengths** for ordinary moves and for challenge windows, and
  whether they differ. Every ending depends on them being long enough that
  an honest player won't miss a move or a refutation because of an outage.
- **Choosing a color in a challenge.** The challenger always plays White.
  The waiting state could record the challenger's color instead.
- **The key path.** The internal key is unspendable for now. Adding the
  key path means computing a MuSig2 aggregate of both players' keys at
  setup, which the joint funding transaction makes possible.
- **The 50-move rule.** `halfmove_clock` would need to be maintained and a
  claim action added. Without it, a player who is ahead can refuse every
  draw offer in a position neither side can win.
- **Threefold repetition.** The state deliberately avoids game history, so
  repetition can't be checked from the current state alone. It might work
  as a claim with evidence, or be left out.
- **Playing off chain.** Players could exchange signed moves off chain and
  use the chain only for disputes, narrowed to a single move by bisection
  as in refereed delegation of computation (Canetti, Riva and Rothblum).
- **Fees and padding.** A move's transaction is about 78,000 WU, of which
  about 65,500 is budget padding: two 1024-element chunks, the same for
  every action. The pruned program is about 7,000 bytes for a move and
  2,000 for a timeout, so most actions need less padding than they carry.
  Padding sized to each action, a cheaper padding mechanism, settling
  cooperatively through the key path, or playing off chain would each
  reduce the fees.
