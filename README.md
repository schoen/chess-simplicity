# Chess rules in SimplicityHL

A SimplicityHL contract that checks the legality of chess moves and
stalemate claims, with Simplex integration tests that run it on a local
Elements regtest node.

## Layout

| Path | Contents |
| --- | --- |
| `chess.simf` | The contract, maintained by hand. Its own `main()` is a small internal test. |
| `simplex/` | Simplex project with the integration tests. |
| `simplex/regenerate.sh` | Derives `simplex/simf/chess.simf` (move sequences) and `simplex/simf/chess_stalemate.simf` (stalemate claims) from `chess.simf`, adding witness-driven `main()` functions and budget padding, plus `_unpadded` variants used only to measure cost. Run it after changing `chess.simf`. |
| `simplex/src/programs.rs` | Compiles the generated programs and spends them on the test network. |
| `simplex/src/cost.rs` | Measures each test fixture's cost, as described in [Measuring cost](#measuring-cost). |
| `simplex/fixtures/` | Rules test cases in FEN and UCI notation: `moves.txt` and `stalemate.txt` are written by hand, and `generate.py` writes `generated.txt` from standard move-generator test positions. `check.py` checks every case with python-chess. |
| `simplex/src/fixtures.rs` | Reads the fixture files into witness values. |
| `simplex/tests/rules.rs` | Unit tests that run every fixture without a node. |
| `simplex/tests/legality.rs`, `stalemate.rs` | Tests that spend the programs on a regtest node, for a selection of the fixtures. |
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

## License

MIT. See [LICENSE](LICENSE).
