# Chess rules in SimplicityHL

A SimplicityHL contract that checks the legality of chess moves and
stalemate claims, with Simplex integration tests that run it on a local
Elements regtest node.

## Layout

| Path | Contents |
| --- | --- |
| `chess.simf` | The rules, maintained by hand. Its own `main()` is a small internal test. |
| `covenant.simf` | The game covenant, which `regenerate.sh` combines with the rules into `simplex/simf/game.simf`. |
| `simplex/` | Simplex project with the integration tests. |
| `simplex/regenerate.sh` | Derives `simplex/simf/chess.simf` (move sequences), `simplex/simf/chess_stalemate.simf` (stalemate claims) and `simplex/simf/game.simf` (the covenant) from `chess.simf` and `covenant.simf`, adding `main()` functions and budget padding, plus `_unpadded` variants used only to measure cost. Run it after changing either file. |
| `simplex/src/programs.rs` | Compiles the generated programs and spends them on the test network. |
| `simplex/src/cost.rs` | Measures each test fixture's cost, as described in [Measuring cost](#measuring-cost). |
| `simplex/fixtures/` | Rules test cases in FEN and UCI notation: `moves.txt` and `stalemate.txt` are written by hand, and `generate.py` writes `generated.txt` from standard move-generator test positions. `check.py` checks every case with python-chess. |
| `simplex/src/fixtures.rs` | Reads the fixture files into witness values. |
| `simplex/tests/rules.rs` | Unit tests that run every fixture without a node. |
| `simplex/mutants.txt`, `simplex/tests/mutants.rs` | Mutation testing: small deliberate bugs in the contract, each of which the fixtures should catch. |
| `simplex/src/game.rs`, `simplex/tests/game.rs`, `game_unsigned.rs` | Unit tests of the game covenant, each spending a game output in a transaction built in the test. |
| `simplex/tests/game_regtest.rs` | Games played on a regtest node, one for each kind of ending, each player broadcasting their own actions. |
| `simplex/tests/legality.rs`, `stalemate.rs` | Tests that spend the programs on a regtest node, for a selection of the fixtures. |
| `notes/rules-design.md` | How the contract checks moves and stalemate claims. |
| `notes/claim-and-rebut.md` | The claim-and-rebut pattern behind the stalemate claim, and where else it applies. |
| `notes/covenant-design.md` | The planned covenant: game setup, moves, endings, and the prize pool. |

## Running the tests

The tests use Simplex 0.4.1 and need its command-line tool and regtest
tools, which `simplexup` installs.

From `simplex/`:

```
./regenerate.sh
simplex test --unit --test-threads 8
simplex test
```

`simplex test --unit` runs the unit tests in `tests/rules.rs` without a
node. Each section of a fixture file is one test, so the sections run in
parallel. Plain `simplex test` also runs the tests that spend the programs on
a regtest node, one at a time.

To add a rules test, add a line to `fixtures/moves.txt` or
`fixtures/stalemate.txt`; the header of each file describes the format. After
changing `fixtures/generate.py`, run it to rewrite `fixtures/generated.txt`,
and copy the section names it prints into `tests/rules.rs`. Then check every
case with python-chess:

```
pip install chess
python3 fixtures/check.py
```

The programs' witnesses use `enum` types, which `simplex build` can't
generate Rust bindings for yet, so the tests compile `simplex/simf/*.simf` directly and the project doesn't use
`simplex build`. Tests build their witnesses from SimplicityHL value syntax
with `ChessWitness`.

`PAD_CHUNKS` and `PAD_CHUNK_LEN` in `regenerate.sh` must match the constants
with the same names in `simplex/src/witness.rs`.

## Mutation testing

`simplex/mutants.txt` lists mutants of `chess.simf`: small changes that each
break one rule, such as castling without checking the rook. For each mutant,
a test in `tests/mutants.rs` applies it to the programs and runs the fixtures
until one of them gets the wrong outcome. A mutant that survives every
fixture shows a rule the fixtures don't cover. Each mutant's `@@ caught by`
line names the fixture that catches it, which runs first. The tests are
ignored by default; from `simplex/`:

```
simplex test --unit --ignored --test-threads 8 --no-fail-fast
```

A test fails if its mutant survives, or if a fixture other than its
`@@ caught by` one catches it; the failure names that fixture. A new mutant
without the line runs the fixtures in turn until one catches it, and fails
the same way, naming the fixture to put in the line. Each
mutant appends a row to `target/mutants.tsv`: its name, `killed`,
`killed-late` or `survived`, the fixture that caught it, the number of
fixtures run, and seconds. Run them after changing the rules in
`chess.simf`, adding mutants for the new code.

## Measuring cost

A spend is checked against its budget using the static cost bound of the
pruned program, which depends on the witness. To record that cost for every
test fixture, set `CHESS_COST_REPORT` to an absolute file path when running
the unit tests. From `simplex/`:

```
rm -f target/costs.tsv
CHESS_COST_REPORT=$PWD/target/costs.tsv simplex test --unit --test-threads 8 --no-fail-fast
```

Each fixture appends a tab-separated row. The columns are:

| Column | Meaning |
| --- | --- |
| `test` | Fixture name |
| `program` | `moves` or `stalemate` |
| `outcome` | `accepted`, or `rejected` if the program rejects the witness (no costs are given) |
| `chess_wu` | Cost of the chess logic alone, measured with the program's `_unpadded` variant |
| `padded_wu` | Cost of the program as broadcast, including the padding |
| `budget_wu` | Budget of the spend as broadcast |
| `headroom_wu` | `budget_wu` minus `padded_wu` |
| `program_bytes`, `witness_bytes` | Serialized sizes of the pruned program and its witness data |

To list the fixtures from most to least expensive:

```
sort -t$'\t' -k4,4nr target/costs.tsv | column -t -s$'\t'
```

## Inspecting the covenant's transactions

The regtest tests of the game covenant can record every transaction they
broadcast. Set `CHESS_TX_LOG` to an absolute file path; from `simplex/`:

```
rm -f target/transactions.tsv
CHESS_TX_LOG=$PWD/target/transactions.tsv simplex test game_to_checkmate_on_regtest
```

Each confirmed transaction appends a tab-separated row: a label such as
`checkmate game: move 15 (e1g1)`, the txid, the weight, and the
transaction in hex, which an Elements transaction decoder such as
`elements-cli decoderawtransaction` can show in full.

## License

MIT. See [LICENSE](LICENSE).
