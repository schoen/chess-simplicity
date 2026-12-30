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
| `simplex/tests/` | `legality.rs` tests move legality; `stalemate.rs` tests stalemate claims. |
| `notes/covenant-design.md` | The planned covenant: game setup, moves, endings, and the prize pool. |

## Running the tests

The tests use Simplex 0.4.1 and need its command-line tool and regtest
tools, which `simplexup` installs.

From `simplex/`:

```
./regenerate.sh
simplex test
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
test fixture, set `CHESS_COST_REPORT` to an absolute file path:

```
cd ~/src/chess/simplex
rm -f target/costs.tsv
CHESS_COST_REPORT=$PWD/target/costs.tsv simplex test --no-fail-fast
```

Each fixture appends a tab-separated row. The columns are:

| Column | Meaning |
| --- | --- |
| `test` | Test name |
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
