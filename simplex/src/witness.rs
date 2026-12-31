use std::collections::HashMap;

use simplex::elements::Program;
use simplex::simplicityhl::{UnresolvedValues, WitnessTypes, WitnessValues};

/// A witness built from SimplicityHL value-syntax strings, the same syntax
/// `.wit` files use, resolved against a program's declared witness types.
///
/// Simplex's generated witness structs can't represent `enum` types, and
/// `Color`, `PieceType`, `GameState` and `Move` all involve them, so the tests
/// build witnesses this way instead.
///
/// Enum variants must be qualified with their enum's name, for example
/// `"Color::White"` rather than `"White"`.
#[derive(Clone, Debug, Default)]
pub struct ChessWitness {
    types: WitnessTypes,
    entries: HashMap<String, String>,
}

impl ChessWitness {
    /// Starts an empty witness for `program`, reading its declared witness types.
    ///
    /// # Errors
    /// If the program doesn't compile.
    pub fn new(program: &Program) -> anyhow::Result<Self> {
        Ok(Self {
            types: program.get_witness_types()?,
            entries: HashMap::new(),
        })
    }

    /// Sets one witness value by its SimplicityHL literal syntax, e.g.
    /// `"(3, 4)"`, `"Some(PieceType::Queen)"`, `"list![((1,4),(3,4),None)]"`.
    #[must_use]
    pub fn set(mut self, name: &str, value_syntax: impl Into<String>) -> Self {
        self.entries.insert(name.to_string(), value_syntax.into());
        self
    }

    /// Sets `BUDGET_PAD_0` through `BUDGET_PAD_{PAD_CHUNKS - 1}` to arrays of
    /// `PAD_CHUNK_LEN` dummy values, a different value for each chunk -- see
    /// the comments in `regenerate.sh` for why the padding exists and why it's
    /// split into chunks. Both constants must match the ones `regenerate.sh`
    /// used to generate the program this witness is built against.
    #[must_use]
    pub fn with_budget_padding(self) -> Self {
        self.with_padding_chunks(8)
    }

    /// Like [`Self::with_budget_padding`], with `chunks` chunks, for a program
    /// generated with that many, such as the game covenant (`GAME_PAD_CHUNKS`
    /// in `regenerate.sh`).
    #[must_use]
    pub fn with_padding_chunks(mut self, chunks: usize) -> Self {
        const PAD_CHUNK_LEN: usize = 1024;
        // Each chunk needs a different value. Identical witness nodes are
        // shared, so equal chunks would be serialized only once and buy
        // budget only once.
        for i in 0..chunks {
            let value = format!("0x{i:064x}");
            let array = format!("[{}]", vec![value; PAD_CHUNK_LEN].join(", "));
            self = self.set(&format!("BUDGET_PAD_{i}"), array);
        }
        self
    }

    /// Resolves every entry except the budget padding against `program`'s
    /// witness types, for a variant of the program built without padding.
    ///
    /// # Errors
    /// If `program` doesn't compile, or the entries don't match its types.
    pub fn resolve_without_padding(&self, program: &Program) -> anyhow::Result<WitnessValues> {
        let entries = self.entries.iter().filter(|(name, _)| !name.starts_with("BUDGET_PAD_"));
        resolve(entries.collect(), &program.get_witness_types()?)
    }
}

fn resolve(entries: HashMap<&String, &String>, types: &WitnessTypes) -> anyhow::Result<WitnessValues> {
    let json = serde_json::to_string(&entries)?;
    let unresolved: UnresolvedValues = serde_json::from_str(&json)?;
    unresolved.resolve(types).map_err(|err| anyhow::anyhow!("{err}"))
}

impl From<ChessWitness> for WitnessValues {
    fn from(witness: ChessWitness) -> Self {
        resolve(witness.entries.iter().collect(), &witness.types)
            .unwrap_or_else(|err| panic!("witness entries should resolve against the program's witness types: {err}"))
    }
}
