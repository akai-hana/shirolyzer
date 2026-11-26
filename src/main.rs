use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, Parser, Subcommand};

use shirolyzer::{
    analysis::{analyze, apostrophe, words, worst},
    commands::{audit, check, compare},
    config::context,
    output::{render, xkb},
    search::generate,
};

#[derive(Parser)]
#[command(name = "shirolyzer", version, about = "Layout analyzer and generator")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
#[allow(clippy::large_enum_variant)]
enum Command {
    /// Analyze a layout with the calibrated pattern model
    Analyze(AnalyzeArgs),
    /// Evaluate apostrophe n-grams and refine punctuation/letter placement
    Apostrophe(ApostropheArgs),
    /// List the highest-cost bigrams and trigrams for a layout
    Worst(WorstArgs),
    /// Score a layout against a common-word frequency list
    Words(WordsArgs),
    /// Generate a layout with the calibrated pattern model
    Generate(GenerateArgs),
    /// Render a 30-character layout as a staggered ASCII keyboard
    Render(RenderArgs),
    /// Generate an XKB symbols file for an existing layout
    Xkb(XkbArgs),
    /// Score reference layouts against a corpus
    Compare(CompareArgs),
    /// Questionnaire and ruling audit for the pattern model
    Audit(AuditArgs),
    /// Verify reference scores and audit rulings against the stored baseline
    #[command(name = "check-baseline")]
    CheckBaseline(CheckArgs),
}

#[derive(Args)]
struct AnalyzeArgs {
    /// 30-character layout to analyze
    layout: Option<String>,
    #[arg(long)]
    config: Option<PathBuf>,
    #[arg(long)]
    layout_flag: Option<String>,
    #[arg(long)]
    name: Option<String>,
    #[arg(long = "primary-corpus", action = clap::ArgAction::Append)]
    primary_corpus: Vec<String>,
    #[arg(long = "secondary-corpus", action = clap::ArgAction::Append)]
    secondary_corpus: Vec<String>,
    #[arg(long)]
    out: Option<PathBuf>,
    #[arg(long = "out-json")]
    out_json: Option<PathBuf>,
}

#[derive(Args)]
struct ApostropheArgs {
    /// 30-character layout to refine (defaults to the latest generate result)
    layout: Option<String>,
    #[arg(long)]
    config: Option<PathBuf>,
    /// Maximum allowed increase in the primary score for a letter swap
    #[arg(long = "primary-tolerance", default_value_t = 0.002, value_parser = parse_finite_non_negative, allow_hyphen_values = true)]
    primary_tolerance: f64,
    /// Number of top single swaps to print
    #[arg(long, default_value_t = 10)]
    top: usize,
    /// Also try moving the apostrophe onto a letter key
    #[arg(long = "apostrophe-to-letter")]
    apostrophe_to_letter: bool,
    #[arg(long)]
    out: Option<PathBuf>,
    #[arg(long = "out-json")]
    out_json: Option<PathBuf>,
}

#[derive(Args)]
struct WorstArgs {
    /// 30-character layout to inspect (defaults to the latest generate result)
    layout: Option<String>,
    #[arg(long)]
    config: Option<PathBuf>,
    #[arg(long = "primary-corpus", action = clap::ArgAction::Append)]
    primary_corpus: Vec<String>,
    /// Show only the first N n-grams per kind; 0 shows all
    #[arg(long, default_value_t = 0)]
    limit: usize,
    #[arg(long)]
    out: Option<PathBuf>,
}

fn parse_polish_rounds(v: &str) -> Result<usize, String> {
    match v.trim().to_ascii_lowercase().as_str() {
        "unlimited" | "inf" | "infinite" | "infinity" | "max" => Ok(usize::MAX),
        n => n.parse::<usize>().map_err(|_| {
            format!(
                "expected a non-negative integer or \"unlimited\", got {:?}",
                v
            )
        }),
    }
}

fn parse_positive_usize(v: &str) -> Result<usize, String> {
    let value = v
        .parse::<usize>()
        .map_err(|_| format!("expected a positive integer, got {v:?}"))?;
    if value == 0 {
        return Err(format!("expected a positive integer, got {v:?}"));
    }
    Ok(value)
}

fn parse_finite_non_negative(v: &str) -> Result<f64, String> {
    let value = v
        .parse::<f64>()
        .map_err(|_| format!("expected a finite non-negative number, got {v:?}"))?;
    if !value.is_finite() || value < 0.0 {
        return Err(format!("expected a finite non-negative number, got {v:?}"));
    }
    Ok(value)
}

fn parse_percentage(v: &str) -> Result<f64, String> {
    let value = parse_finite_non_negative(v)?;
    if value > 100.0 {
        return Err(format!(
            "expected a finite percentage between 0 and 100, got {v:?}"
        ));
    }
    Ok(value)
}

fn parse_time_budget(v: &str) -> Result<f64, String> {
    generate::parse_budget(v).map_err(|error| error.to_string())
}

#[derive(Args)]
struct WordsArgs {
    /// 30-character layout to inspect (defaults to the latest generate result)
    layout: Option<String>,
    #[arg(long)]
    config: Option<PathBuf>,
    /// Word-frequency file: "word count" per line, or one word per line
    #[arg(long)]
    wordlist: PathBuf,
    /// Use only the top N words by frequency; 0 uses all
    #[arg(long, default_value_t = 10_000)]
    limit: usize,
    /// Number of words to print per section
    #[arg(long, default_value_t = 20)]
    top: usize,
    /// Ignore words below this frequency
    #[arg(long = "min-frequency", default_value_t = 0.0, value_parser = parse_finite_non_negative, allow_hyphen_values = true)]
    min_frequency: f64,
    #[arg(long)]
    out: Option<PathBuf>,
    #[arg(long = "out-json")]
    out_json: Option<PathBuf>,
    /// Write a parsed letter/bigram/trigram corpus for use with generate
    #[arg(long = "out-corpus")]
    out_corpus: Option<PathBuf>,
}

#[derive(Args)]
struct GenerateArgs {
    #[arg(long)]
    config: Option<PathBuf>,
    #[arg(long = "seed-layout", action = clap::ArgAction::Append)]
    seed_layout: Vec<String>,
    /// Also start from the named layout in the references file (repeatable)
    #[arg(long = "seed-reference", action = clap::ArgAction::Append)]
    seed_reference: Vec<String>,
    /// Also start from every (allowed) layout in the references file
    #[arg(long = "seed-all-references")]
    seed_all_references: bool,
    /// Name of the generated artifact directory under `runs/`
    #[arg(long, alias = "name")]
    layout: Option<String>,
    #[arg(long = "primary-corpus", action = clap::ArgAction::Append)]
    primary_corpus: Vec<String>,
    #[arg(long = "secondary-corpus", action = clap::ArgAction::Append)]
    secondary_corpus: Vec<String>,
    #[arg(long)]
    references: Option<PathBuf>,
    #[arg(long = "primary-sacrifice", value_parser = parse_percentage, allow_hyphen_values = true)]
    primary_sacrifice: Option<f64>,
    #[arg(long, default_value_t = 28)]
    runs: usize,
    #[arg(long, default_value_t = 200_000)]
    iters: usize,
    /// ILS rounds per candidate (must be at least 1)
    #[arg(long, default_value_t = 8, value_parser = parse_positive_usize)]
    ils: usize,
    /// Number of diverse top layouts advanced to ILS (must be at least 1)
    #[arg(long = "ils-candidates", default_value_t = 4, value_parser = parse_positive_usize)]
    ils_candidates: usize,
    /// Perturbation rounds per candidate in the secondary phase (default: same as --ils; 0 only scores them)
    #[arg(long = "secondary-rounds")]
    secondary_rounds: Option<usize>,
    /// Random starts run per batch; batches are sequential so early stopping can occur between them (must be at least 1)
    #[arg(long = "batch-size", default_value_t = 8, value_parser = parse_positive_usize)]
    batch_size: usize,
    /// Stop after the best letter placement is found by this many random starts (0 disables)
    #[arg(long = "stop-hits", default_value_t = 0)]
    stop_hits: usize,
    /// Stop after this many consecutive batches without a primary improvement (0 disables)
    #[arg(long = "stop-stale-batches", default_value_t = 0)]
    stop_stale_batches: usize,
    #[arg(long = "valid-tolerance", default_value_t = 0.002, value_parser = parse_finite_non_negative, allow_hyphen_values = true)]
    valid_tolerance: f64,
    #[arg(long = "secondary-tolerance", default_value_t = 0.005, value_parser = parse_finite_non_negative, allow_hyphen_values = true)]
    secondary_tolerance: f64,
    #[arg(long = "min-layout-distance", default_value_t = 4)]
    min_layout_distance: usize,
    /// Maximum number of valid layouts to report (must be at least 1)
    #[arg(long = "max-valid", default_value_t = 8, value_parser = parse_positive_usize)]
    max_valid: usize,
    /// Max polish rounds per candidate: a number, "unlimited" (default), or 0 to
    /// disable.  Polishing always stops early once a round finds no improvement.
    #[arg(long = "polish-rounds", default_value = "unlimited", value_parser = parse_polish_rounds)]
    polish_rounds: usize,
    #[arg(long = "polish-candidates", default_value_t = 4)]
    polish_candidates: usize,
    #[arg(long = "append-references")]
    append_references: Option<PathBuf>,
    #[arg(long)]
    seed: Option<u64>,
    #[arg(long = "time-budget", value_parser = parse_time_budget, allow_hyphen_values = true)]
    time_budget: Option<f64>,
    /// List every distinct layout from the anneal stage, with its layout string
    #[arg(long, short = 'v')]
    verbose: bool,
    #[arg(long)]
    xkb: bool,
    #[arg(long = "xkb-name")]
    xkb_name: Option<String>,
    #[arg(long)]
    out: Option<PathBuf>,
    #[arg(long = "out-json")]
    out_json: Option<PathBuf>,
}

#[derive(Args)]
struct RenderArgs {
    layout: String,
    #[arg(long)]
    config: Option<PathBuf>,
    #[arg(long)]
    both: bool,
}

#[derive(Args)]
struct XkbArgs {
    #[arg(long)]
    layout: String,
    #[arg(long)]
    name: Option<String>,
    #[arg(long)]
    out: Option<PathBuf>,
    #[arg(long)]
    install: bool,
}

#[derive(Args)]
struct CompareArgs {
    #[arg(long)]
    config: Option<PathBuf>,
    #[arg(long = "primary-corpus", conflicts_with = "corpus_json")]
    primary_corpus: Option<String>,
    /// Read an external letters/bigrams/trigrams JSON bundle (comparison only)
    #[arg(long = "corpus-json")]
    corpus_json: Option<PathBuf>,
    #[arg(long)]
    refs: Option<PathBuf>,
}

#[derive(Args)]
struct AuditArgs {
    /// Legacy model configuration name
    config_name: Option<String>,
    #[arg(long = "model-config")]
    model_config: Option<String>,
    #[arg(long = "config")]
    config_file: Option<PathBuf>,
    #[arg(long = "primary-corpus", action = clap::ArgAction::Append)]
    primary_corpus: Vec<String>,
    #[arg(long = "secondary-corpus", action = clap::ArgAction::Append)]
    secondary_corpus: Vec<String>,
    #[arg(long)]
    rulings: Option<PathBuf>,
    #[arg(long)]
    out: Option<PathBuf>,
    #[arg(long = "out-json")]
    out_json: Option<PathBuf>,
}

#[derive(Args)]
struct CheckArgs {
    #[arg(long)]
    baseline: Option<PathBuf>,
    #[arg(long)]
    corpus: Option<PathBuf>,
    #[arg(long)]
    config: Option<PathBuf>,
    #[arg(long)]
    rulings: Option<PathBuf>,
    #[arg(long, default_value_t = 1e-9, value_parser = parse_finite_non_negative, allow_hyphen_values = true)]
    tolerance: f64,
    #[arg(long)]
    write: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Analyze(args) => {
            let layout = args.layout.or(args.layout_flag);
            analyze::run(analyze::AnalyzeArgs {
                layout: layout.as_deref(),
                config: args.config.as_deref(),
                name: args.name.as_deref(),
                primary_corpus: &args.primary_corpus,
                secondary_corpus: &args.secondary_corpus,
                out: args.out.as_deref(),
                out_json: args.out_json.as_deref(),
            })
        }
        Command::Apostrophe(args) => apostrophe::run(apostrophe::ApostropheArgs {
            layout: args.layout.as_deref(),
            config: args.config.as_deref(),
            primary_tolerance: args.primary_tolerance,
            top: args.top,
            apostrophe_to_letter: args.apostrophe_to_letter,
            out: args.out.as_deref(),
            out_json: args.out_json.as_deref(),
        }),
        Command::Worst(args) => worst::run(worst::WorstArgs {
            layout: args.layout.as_deref(),
            config: args.config.as_deref(),
            primary_corpus: &args.primary_corpus,
            limit: args.limit,
            out: args.out.as_deref(),
        }),
        Command::Words(args) => words::run(words::WordsArgs {
            layout: args.layout.as_deref(),
            config: args.config.as_deref(),
            wordlist: &args.wordlist,
            limit: args.limit,
            top: args.top,
            min_frequency: args.min_frequency,
            out: args.out.as_deref(),
            out_json: args.out_json.as_deref(),
            out_corpus: args.out_corpus.as_deref(),
        }),
        Command::Generate(args) => generate::run(generate::GenerateArgs {
            config: args.config.as_deref(),
            seed_layout: args.seed_layout,
            seed_reference: args.seed_reference,
            seed_all_references: args.seed_all_references,
            layout: args.layout,
            primary_corpus: args.primary_corpus,
            secondary_corpus: args.secondary_corpus,
            references: args.references,
            primary_sacrifice: args.primary_sacrifice,
            runs: args.runs,
            iters: args.iters,
            ils: args.ils,
            ils_candidates: args.ils_candidates,
            secondary_rounds: args.secondary_rounds,
            batch_size: args.batch_size,
            stop_hits: args.stop_hits,
            stop_stale_batches: args.stop_stale_batches,
            valid_tolerance: args.valid_tolerance,
            secondary_tolerance: args.secondary_tolerance,
            min_layout_distance: args.min_layout_distance,
            max_valid: args.max_valid,
            polish_rounds: args.polish_rounds,
            polish_candidates: args.polish_candidates,
            append_references: args.append_references,
            seed: args.seed,
            time_budget: args.time_budget,
            verbose: args.verbose,
            xkb: args.xkb,
            xkb_name: args.xkb_name,
            out: args.out,
            out_json: args.out_json,
        }),
        Command::Render(args) => {
            let text = if args.both {
                let ctx = context::Context::load(args.config.as_deref())?;
                let annotated = render::render(&args.layout, Some(&ctx.cfg.finger_tokens))
                    .map_err(anyhow::Error::msg)?;
                format!(
                    "{}\n\n{}",
                    annotated,
                    render::render(&args.layout, None).map_err(anyhow::Error::msg)?
                )
            } else {
                render::render(&args.layout, None).map_err(anyhow::Error::msg)?
            };
            println!("{}", text);
            Ok(())
        }
        Command::Xkb(args) => {
            let name = args.name.clone().unwrap_or(xkb::safe_name(&args.layout)?);
            let dir = shirolyzer::util::paths::layout_xkb_dir(&name);
            let path = args.out.clone().unwrap_or_else(|| dir.join(&name));
            xkb::write(&path, &args.layout, &name)?;
            println!("wrote {}", path.display());
            if args.install {
                let script = xkb::write_install_script(&dir)?;
                let status = std::process::Command::new(script)
                    .arg(&path)
                    .arg(&name)
                    .status()?;
                if !status.success() {
                    return Err(anyhow::anyhow!("xkb install script failed"));
                }
            }
            Ok(())
        }
        Command::Compare(args) => compare::run(
            args.config.as_deref(),
            args.primary_corpus.as_deref(),
            args.corpus_json.as_deref(),
            args.refs.as_deref(),
        ),
        Command::Audit(args) => audit::run(audit::AuditArgs {
            config_name: args.model_config.as_deref().or(args.config_name.as_deref()),
            config_file: args.config_file.as_deref(),
            primary_corpus: &args.primary_corpus,
            secondary_corpus: &args.secondary_corpus,
            rulings: args.rulings.as_deref(),
            out: args.out.as_deref(),
            out_json: args.out_json.as_deref(),
        }),
        Command::CheckBaseline(args) => check::run(check::CheckArgs {
            baseline: args.baseline.as_deref(),
            corpus: args.corpus.as_deref(),
            config: args.config.as_deref(),
            rulings: args.rulings.as_deref(),
            tolerance: args.tolerance,
            write: args.write,
        }),
    }
}
