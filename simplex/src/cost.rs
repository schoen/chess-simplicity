//! Static cost bounds of the chess programs for particular witnesses,
//! computed in process, without a network.
//!
//! A spend's cost is checked against its budget using the static cost bound
//! of the *pruned* program: every `case` branch the execution never took is
//! replaced by a hidden node that costs nothing, and each remaining `case`
//! is charged for its more expensive branch. So the cost depends on the
//! witness, and this module measures it for the witnesses the tests use.
//!
//! Set the `CHESS_COST_REPORT` environment variable to a file path, and each
//! test fixture appends one tab-separated row to that file. The columns are
//! listed in [`HEADER`].

use std::fs::OpenOptions;
use std::io::Write;

use simplex::elements::Program;
use simplex::simplicityhl::WitnessValues;
use simplex::simplicityhl::dummy_env;
use simplex::simplicityhl::simplicity::bitcoin::Weight;

use crate::programs::compile;
use crate::witness::ChessWitness;

/// Environment variable naming the file that cost rows are appended to.
pub const REPORT_ENV: &str = "CHESS_COST_REPORT";

/// The columns of a cost row. A header line isn't written, because tests run
/// in parallel processes; prepend this when reading the file.
pub const HEADER: &str = "test\tprogram\toutcome\tchess_wu\tpadded_wu\tbudget_wu\theadroom_wu\tprogram_bytes\twitness_bytes";

/// The measured cost of one program with one witness.
#[derive(Clone, Copy, Debug)]
pub struct Cost {
    /// Static cost bound of the pruned program, in weight units, rounded up
    /// as the budget comparison does.
    pub cost_wu: u64,
    /// Serialized size of the pruned program.
    pub program_bytes: usize,
    /// Serialized size of the Simplicity witness data.
    pub witness_bytes: usize,
    /// The budget a spend with this program and witness gets: the serialized
    /// witness stack size plus 50, for a program in a single-leaf taproot tree.
    pub budget_wu: u64,
}

/// Measures `program`'s cost with `witness`.
///
/// # Errors
/// If the program doesn't compile, the witness doesn't satisfy it, or the
/// program rejects the witness (so pruning, which runs the program, fails).
pub fn measure(program: &Program, witness: WitnessValues) -> anyhow::Result<Cost> {
    let satisfied = program.load()?.satisfy(witness).map_err(|e| anyhow::anyhow!("{e}"))?;
    let pruned = satisfied.redeem().prune(&dummy_env::dummy()).map_err(|e| anyhow::anyhow!("{e}"))?;
    let cost_wu = Weight::from(pruned.bounds().cost).to_wu();
    let (program_bytes, witness_bytes) = pruned.to_vec_with_witness();

    // The witness stack a spend carries: the Simplicity witness, the
    // program, its 32-byte CMR, and a 33-byte control block.
    let items = [witness_bytes.len(), program_bytes.len(), 32, 33];
    let stack_bytes = compact_size_len(items.len()) + items.iter().map(|&n| compact_size_len(n) + n).sum::<usize>();

    Ok(Cost {
        cost_wu,
        program_bytes: program_bytes.len(),
        witness_bytes: witness_bytes.len(),
        budget_wu: stack_bytes as u64 + 50,
    })
}

/// If `CHESS_COST_REPORT` is set, measures `witness` against the padded
/// program it was built for and against the unpadded variant, and appends a
/// row to the report. Does nothing otherwise.
///
/// `chess_wu` is the unpadded cost, the chess logic alone. `padded_wu`,
/// `budget_wu` and `headroom_wu` describe the spend as broadcast. A fixture
/// the program rejects gets the outcome `rejected` and no costs, since a
/// rejected spend has no pruned program to measure.
///
/// # Panics
/// If the report file can't be written.
pub fn record(padded_source: &'static str, unpadded_source: &'static str, witness: &ChessWitness) {
    let Some(path) = std::env::var_os(REPORT_ENV) else {
        return;
    };
    let test = std::thread::current()
        .name()
        .unwrap_or("unknown")
        .trim_end_matches("__smplx_test")
        .to_string();
    let program_name = if padded_source == crate::programs::CHESS_SOURCE {
        "moves"
    } else {
        "stalemate"
    };

    let padded = compile(padded_source);
    let unpadded = compile(unpadded_source);
    let unpadded_values = witness
        .resolve_without_padding(&unpadded)
        .unwrap_or_else(|err| panic!("witness should resolve against the unpadded program: {err}"));
    let measured = measure(&unpadded, unpadded_values).and_then(|chess| {
        let full = measure(&padded, witness.clone().into())?;
        Ok((chess, full))
    });

    let row = match measured {
        Ok((chess, full)) => format!(
            "{test}\t{program_name}\taccepted\t{}\t{}\t{}\t{}\t{}\t{}",
            chess.cost_wu,
            full.cost_wu,
            full.budget_wu,
            full.budget_wu as i64 - full.cost_wu as i64,
            full.program_bytes,
            full.witness_bytes,
        ),
        Err(_) => format!("{test}\t{program_name}\trejected\t\t\t\t\t\t"),
    };

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .unwrap_or_else(|err| panic!("can't open the {REPORT_ENV} file: {err}"));
    // One write per row, so rows from parallel test processes don't interleave.
    file.write_all(format!("{row}\n").as_bytes())
        .unwrap_or_else(|err| panic!("can't write the {REPORT_ENV} file: {err}"));
}

/// Length of Bitcoin's CompactSize encoding of `n`.
fn compact_size_len(n: usize) -> usize {
    match n {
        0..=0xfc => 1,
        0xfd..=0xffff => 3,
        0x1_0000..=0xffff_ffff => 5,
        _ => 9,
    }
}
