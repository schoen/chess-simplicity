# Claim and rebut

A Simplicity contract can't act on its own. It only accepts or rejects
transactions that someone proposes, and it can only afford checks whose cost
is bounded in advance. Many facts a contract needs are out of its reach
under those limits: that a chess player has no legal move, that a channel
state is the latest one, that a long computation was carried out correctly.

The claim-and-rebut pattern handles such facts. One party *claims* the fact,
and the claim takes effect after a challenge window unless another party
*rebuts* it with a short witness that the contract can check. This note
explains the pattern with the chess covenant's stalemate claim as the
example, then describes the conditions it needs and where else it applies.

## The stalemate claim

A stalemated player has no legal move. Checking that on chain would mean
trying every move of every piece, far more than one transaction can afford.
In the chess covenant ([covenant-design.md](covenant-design.md)), the player
to move instead claims stalemate:

1. The claim has to meet a cheap precondition: the claimant isn't in check
   (`is_valid_stalemate_claim`).
2. During a challenge window, the opponent can rebut the claim with a single
   legal move for the claimant. The contract checks it with one call to
   `is_legal_move`, and a rebutted claimant forfeits the game.
3. If nobody rebuts the claim before the window closes, it stands, and the
   prize pool is split.

Finding a legal move is trivial off chain, and the opponent profits from
finding one, so a false claim is rebutted whenever the opponent is paying
attention. The chain only ever checks one move.

Checkmate needs no claim of its own, because it's the same pattern with the
claim left implicit. When a player's turn begins, the position implicitly
claims "you have no move". The player rebuts it by moving before the deadline,
and if the deadline passes, the opponent wins.

## Why it works

**The chain can check witnesses, not searches.** "There is a legal move" can
come with a witness: the move. "There is no legal move" is a statement about
every move and has no short witness. Both are decidable, since a position
has finitely many moves and legality is computable, but deciding the
universal one means trying every move, which costs far more than a
transaction can pay. So the chain can afford to verify an existential
statement given its witness, but not a universal one. A universal statement
∀x P(x) has the negation ∃x ¬P(x), so claim-and-rebut accepts ∀x P(x) when
nobody exhibits a counterexample x in time.

Over a finite domain, if the claim is false, a counterexample exists, and an
honest party can always find one by searching off chain. Over an unbounded
domain, a counterexample may exist that nobody can find, so an unrebutted
claim shows only that nobody found one.

**The negation decides who provides the witness.** Whoever wants a universal
claim accepted asserts it and relies on the default. Whoever wants it
rejected has to find and submit the counterexample. A design works only if
the party who can find the witness is also a party who gains by submitting
it.

**A missing rebuttal decides for the claim.** If nobody responds, the claim
stands. The rebutting side therefore carries the risk of being absent, as
well as the work of finding the witness.

**Search is cheap off chain and expensive on chain.** The rebutting party can
search as hard as it likes before submitting one witness, so the contract's
cost is bounded by the cost of checking a single rebuttal.

**Timelocks are native.** Elements and Bitcoin express "unless rebutted
before block height H" directly, so the window needs no other mechanism.

## Conditions

The pattern is sound only when all of the following hold. They form a
checklist for a new design.

1. **A rebuttal is a short witness that is cheap to check.** In chess it's a
   single move.
2. **Someone has a reason to rebut.** Usually a false claim costs the
   rebutting party money. If many parties benefit only a little, each may
   leave the work to someone else.
3. **The rebutting party can get a transaction confirmed within the window.**
   The window has to be longer than realistic outages and periods of high
   fees or censorship.
4. **A false claim costs the claimant something.** A forfeit or a bond
   deters only a claimant who has something to lose. In chess, a player who
   is already losing risks nothing more by claiming a false stalemate.
5. **The rebutting party can see the claimed state.** It has to be on chain,
   or committed to on chain with the data available to the parties.
6. **The delay is acceptable.** Every honest claim waits out the window.

When a fact needs more than one round to settle, the pattern extends to a
game: the claimant answers a rebuttal, the challenger answers again, and
each round narrows the dispute until the chain can check a single step.

## Where else it applies

Several Bitcoin and blockchain designs rest on the same pattern, with
different kinds of rebuttal:

| Design | Claim | Rebuttal |
| --- | --- | --- |
| Lightning channel closing ([BOLT 3](https://github.com/lightning/bolts/blob/master/03-transactions.md), [BOLT 5](https://github.com/lightning/bolts/blob/master/05-onchain.md)) | A broadcast commitment transaction is the channel's latest state; its owner's funds are locked for `to_self_delay` blocks | The revocation secret for that state, which proves it outdated; the counterparty takes the whole channel |
| Vaults (for example [BIP 345](https://github.com/bitcoin/bips/blob/master/bip-0345.mediawiki), or pre-signed transactions) | A withdrawal, which completes after a delay | A spend with the recovery key, which sends the funds to a recovery address |
| Optimistic rollups ([OP Stack fault proofs](https://specs.optimism.io/fault-proof/index.html)) | The result of executing a batch of transactions | A bisection game that narrows the dispute to one instruction, which the chain executes |
| [BitVM](https://bitvm.org/bitvm.pdf) | The result of a computation too large for one Bitcoin script | A sequence of challenges and responses that ends in checking one step on chain |

Other contracts that could use it:

- **Games** with endings defined by the absence of a move, such as Go or
  checkers, and card games whose disputes come down to a single play.
- **Claims of absence or optimality**, such as "this bid is the highest" or
  "no valid claim to this payout exists", each rebutted by one
  counterexample.
- **Results of expensive computations**, accepted unless someone points out
  a step that was carried out incorrectly.

## Where it fits poorly

- **The rebuttal depends on facts the chain can't check**, such as whether
  an event happened in the world. The contract then needs an oracle, and
  the pattern only moves the trust to it.
- **Nobody has a strong enough reason to watch**, or watching costs more
  than what is at stake.
- **An answer is needed at once.** The window delays every honest claim.
- **The claimant can't be penalized.** The contract still rejects rebutted
  claims, but nothing discourages false claims that delay everyone.
