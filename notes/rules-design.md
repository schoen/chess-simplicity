# How the rules are checked

`chess.simf` decides whether a proposed move is legal in a given game state,
and whether a stalemate claim is valid. This note describes the structure of
that check. The comments in `chess.simf` give the details of each function.

## Data

| Type | Shape |
| --- | --- |
| `Square` | `Option<(Color, PieceType)>`, with `Color` and `PieceType` as enums |
| `Board` | `[[Square; 8]; 8]`, indexed by rank, then file |
| `Coord` | `(u8, u8)`, rank then file; `(0, 0)` is a1 |
| `GameState` | `(Board, Color, CastlingRights, Option<Coord>, u8)`: the board, the side to move, four castling rights, the en passant target square, and a halfmove clock that the rules don't use yet |
| `Move` | `(Coord, Coord, Option<PieceType>)`: from, to, and the promotion choice |

The state holds everything that depends on earlier moves, so a move can be
judged without the game's history. Castling rights only ever narrow: a right
is lost when its king or rook moves, or when anything moves onto the rook's
home square. The en passant target is set by a two-square pawn push and
cleared by the next move.

The rules assume the game started from the standard position. For example,
castling trusts that a side holding a right still has its king on its home
square. A state that couldn't arise in a game may be judged incorrectly.

## Looking up squares

SimplicityHL doesn't support indexing an array with a run-time value. Reading
a square selects a rank, then a square within it, each by a three-comparison
binary search over eight values. Writing a square rebuilds the rank and the
board, comparing each position with the index.

Neither operation is safe for indices of 8 or more: a read returns a square
on the last rank or file, and a write is dropped. So `is_legal_move` checks
both coordinates of a move before anything else, and every other function
can assume valid coordinates.

## Judging a move

`is_legal_move` checks, in order:

1. Both coordinates are on the board.
2. The source square holds a piece of the side to move, and the destination
   doesn't hold one of that side's pieces.
3. The move fits the piece:
   - **Knight:** the knight's offset.
   - **Bishop, rook, queen:** a diagonal or straight line, with every square
     strictly between the two empty. The path check walks up to six squares
     toward the destination, one rank and one file step at a time.
   - **King:** one square in any direction, or castling (below).
   - **Pawn:** one square forward to an empty square; two squares from its
     starting rank with both squares empty; one square diagonally forward
     onto an enemy piece; or en passant (below).
4. The promotion field is consistent: a pawn move to the last rank names a
   knight, bishop, rook or queen, and every other move names nothing.
5. After the move, the mover's king isn't attacked. This one check covers
   pins, moving into check, and failing to answer a check.

The cheaper checks come first and gate the expensive one with `match`.
SimplicityHL evaluates every argument of a function call, so
`and(cheap, expensive)` would pay for the expensive check even when the
cheap one fails.

**Castling** is a king moving two files along its rank. It needs the
right, the rook on its home square, empty squares between them, and the
king's square, the square it passes over and its destination all
unattacked. The king's destination being unattacked makes step 5
unnecessary.

**En passant** is a pawn's diagonal move onto the en passant target. Its
self-check test removes the captured pawn as well, since that can expose the
king along the rank.

## Attack detection

`is_square_attacked(board, target, by_white)` looks outward from the target
square instead of at every enemy piece:

- **Knights and kings:** the eight squares at each piece's offsets, skipping
  any that fall off the board.
- **Pawns:** the two squares from which an enemy pawn would capture onto the
  target.
- **Sliding pieces:** eight rays. Each ray walks up to seven squares to the
  first occupied one, and checks whether it holds an enemy rook or queen on
  a straight ray, or an enemy bishop or queen on a diagonal one.

To test whether a king is attacked, `find_king` scans the 64 squares with
`for_while` and stops at the king, so the board doesn't need to store the
king's position separately.

## Applying a move

`apply_move_step` asserts that a move is legal, then produces the next state:
it moves the piece, also moving the rook when castling, removing the captured
pawn for en passant, and replacing a promoting pawn. It then narrows the
castling rights, sets or clears the en passant target, and passes the turn.

## Stalemate claims

The program can't show that a side has no legal move without enumerating
every move. So a stalemate claim is checked only for what it can check
cheaply, that the side to move isn't in check. The claim then stands unless
someone refutes it within a challenge window by giving a legal move for that
side, which `refutes_stalemate_claim` checks. The window belongs to the
covenant described in [covenant-design.md](covenant-design.md).

## Cost

A spend is charged for the longest path through its program, so every
lookup costs as much as its deepest branch, and each ray walk and path check
costs its full length. A single legal move in the fixtures costs between
about 6,000 and 16,000 WU, with castling the most expensive. The test
programs in `simplex/simf/` fold `apply_move_step` over up to seven moves;
the most expensive fixture, a seven-move sequence, costs about 113,000 WU.
