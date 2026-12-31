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

1. **Setup.** Each player deposits a matching amount with a `DepositAnte`
   action, which also reveals that player's public key in a witness field.
   The deposits end up in a single UTXO holding the whole prize pool. Play
   begins once two different players have deposited.
2. **Play.** Each transaction spends the game UTXO and creates the next
   one, carrying the updated state. A `Move` must be signed by the key of
   the player whose turn it is, and must arrive before the current
   deadline.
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

For the same reason, the deadline for the player to move is stored in the
state as an absolute block height. A relative timelock restarts with every
spend, so any action that spends the UTXO without passing the turn would
otherwise reset the player's own clock.

## Endings

| Ending | How | Payout |
| --- | --- | --- |
| Checkmate | The mated player can't move, and the move timeout expires | Opponent takes the pool |
| Abandonment | The player to move doesn't move in time | Opponent takes the pool |
| Stalemate | `ClaimStalemate` by the player to move, unrefuted | Pool split in half |
| Refuted stalemate claim | The opponent shows a legal move for the claimant | Claimant forfeits; the opponent takes the pool |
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

- `is_legal_move`, `apply_move_step` and the `GameState` representation,
  including castling rights and the en passant target.
- `is_valid_stalemate_claim` and `refutes_stalemate_claim`.
- The `GameAction` enum: `Move`, `ClaimStalemate`, `OfferDraw`,
  `AcceptDraw` and `Resign`. Nothing dispatches on it yet. Under this
  design, `OfferDraw` becomes a flag on `Move` instead of a separate
  action, and the enum also needs `DepositAnte`, the refutation, and the
  timeout claim.
- `halfmove_clock` in `GameState`, carried through unchanged.

## Needed before a prize pool

1. **Binding actions to keys.** `is_legal_move` checks whose turn it is,
   not who signed. The covenant has to check the mover's signature against
   the key revealed at setup.
2. **A timeout path**, so that a player who stops moving, whether
   checkmated or absent, can't lock the pool forever. The same timelock
   mechanism serves the stalemate challenge window.
3. **Carrying state between transactions** (see the open questions).

## Open questions

- **Carrying state between transactions.** The next output presumably
  commits to the new `GameState` (for example, through its script or a
  hash the next witness must match), but this hasn't been designed.
- **Who may refute a stalemate claim.** The claimant's opponent has the
  incentive, but the rule could allow anyone.
- **Timeout lengths** for ordinary moves and for challenge windows, and
  whether they differ. Every ending depends on them being long enough that
  an honest player won't miss a move or a refutation because of an outage.
- **Setup and the aggregate key.** The internal key has to aggregate both
  players' keys, which are only known once both have deposited. How the
  deposits move into a game UTXO with that key hasn't been designed. If
  the key path is left out, the internal key can be an unspendable one.
- **Fees.** "Half of the remaining pool" leaves room for fees paid during
  the game; who pays them is undecided.
- **The 50-move rule.** `halfmove_clock` would need to be maintained and a
  claim action added. Without it, a player who is ahead can refuse every
  draw offer in a position neither side can win.
- **Threefold repetition.** The state deliberately avoids game history, so
  repetition can't be checked from the current state alone. It might work
  as a claim with evidence, or be left out.
- **Playing off chain.** Players could exchange signed moves off chain and
  use the chain only for disputes, narrowed to a single move by bisection
  as in refereed delegation of computation (Canetti, Riva and Rothblum).
- **Budget.** Each transaction checks one action, so per-spend cost should
  be like the single-move tests, but the covenant's own checks add to it.
