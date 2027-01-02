use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::fs;
use std::path::{Path, PathBuf};

use autoatlas::analyze::analyze_and_write;
use autoatlas::assess::{assess_repo_with_options, load_baseline, write_assessment_artifacts, write_baseline, AssessOptions};
use autoatlas::config::{load_config, write_config_if_missing};
use autoatlas::link::{run_link, LinkOptions};
use autoatlas::prompt::{generate_fix_prompt, generate_prompt, write_prompt_artifacts, PromptOptions};
use autoatlas::model::Assessment;

#[derive(Parser)]
#[command(name = "atlas", version, about = "AutoAtlas 鈥?language-agnostic AI codebase compiler")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create .autoatlas/quality.yaml
    Init {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        force: bool,
    },
    /// Scan a repository and write project.map.json, dependency.graph.json, report.md
    Analyze {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Quality findings + Quality Passport
    Assess {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        no_baseline: bool,
        #[arg(long)]
        json: bool,
        /// Execute the external commands configured under `commands:` in .autoatlas/quality.yaml
        /// (never runs unless this flag is passed). Required failures block; optional failures are advisory.
        #[arg(long)]
        run_commands: bool,
        /// Import a SARIF 2.1.0 report and turn its results into findings (repeatable; relative to the current directory)
        #[arg(long = "sarif", value_name = "FILE")]
        sarif: Vec<PathBuf>,
    },
    /// CI gate: exit 0 pass, 1 blocked/unknown, 2 error
    Gate {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        no_baseline: bool,
        #[arg(long)]
        quiet: bool,
        /// Execute the external commands configured under `commands:` in .autoatlas/quality.yaml
        /// (never runs unless this flag is passed). Required failures block; optional failures are advisory.
        #[arg(long)]
        run_commands: bool,
        /// Import a SARIF 2.1.0 report and turn its results into findings (repeatable; relative to the current directory)
        #[arg(long = "sarif", value_name = "FILE")]
        sarif: Vec<PathBuf>,
    },
    /// One-command repository audit: compact verdict summary (exit 0 pass, 1 blocked/unknown, 2 error)
    Audit {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Emit the compact audit summary as a single JSON object
        #[arg(long)]
        json: bool,
    },
    /// Read-only evidence-chain projection from existing assessment artifacts
    Evidence {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Emit the EvidenceBundle as JSON on stdout
        #[arg(long)]
        json: bool,
        /// Write the pretty-printed EvidenceBundle JSON to this file (parent directories are created)
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
        /// Also project the recorded attempts of this run id from .autoatlas/runs/<ID>/run.json
        #[arg(long, value_name = "ID")]
        run: Option<String>,
    },
    /// Build a deterministic Change Proof, generate Ed25519 keys, sign a proof, or verify a proof's self-integrity and optional signature
    Proof {
        #[command(subcommand)]
        action: Option<ProofAction>,
        /// Repository root (default: current directory)
        #[arg(value_name = "PATH", default_value = ".")]
        path: PathBuf,
        /// Run id under .autoatlas/runs/<ID> (default: the newest run by startedAt)
        #[arg(long, value_name = "ID")]
        run: Option<String>,
        /// Emit the Change Proof JSON on stdout
        #[arg(long)]
        json: bool,
        /// Write the pretty-printed Change Proof JSON to this file (parent directories are created); the only write
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
    },
    /// Render a deterministic shields-style SVG verdict badge
    Badge {
        /// Repository to audit (default: current directory); not allowed with --from-json
        #[arg(value_name = "PATH", conflicts_with = "from_json")]
        path: Option<PathBuf>,
        /// Write the SVG to this file instead of stdout (parent directories are created)
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
        /// Read an `atlas audit --json` summary or a full assessment.json instead of auditing PATH; `-` reads stdin
        #[arg(long = "from-json", value_name = "FILE|-")]
        from_json: Option<String>,
    },
    /// Auto rewrite loop: gate -> fix prompt -> agent -> re-verify -> bounded retry
    Rewrite {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Shell command for any CLI coding agent; the prompt is written to its stdin.
        /// Falls back to the ATLAS_AGENT_CMD environment variable. Not needed when already green.
        #[arg(long = "agent-cmd", value_name = "SHELL_CMD")]
        agent_cmd: Option<String>,
        /// Use .autoatlas/prompts/<ID>.md from the source project on the first attempt
        #[arg(long, value_name = "ID")]
        task: Option<String>,
        /// Maximum agent attempts (each attempt is followed by a fresh verification)
        #[arg(long = "max-attempts", default_value_t = 3)]
        max_attempts: usize,
        /// Per-attempt timeout in seconds; on expiry the agent process tree is killed
        #[arg(long = "timeout-secs", default_value_t = 600.0)]
        timeout_secs: f64,
        /// Edit the real project in place (snapshot backup first; auto-restored on failure)
        #[arg(long = "in-place")]
        in_place: bool,
        /// Ignore .autoatlas/baseline.json during preflight and verification
        #[arg(long = "no-baseline")]
        no_baseline: bool,
        /// Also execute the external commands configured under `commands:` in quality.yaml
        /// (preflight and every verification; required failures/timeouts block).
        #[arg(long = "run-commands")]
        run_commands: bool,
        /// Import a SARIF 2.1.0 report into the preflight and every verification (repeatable;
        /// relative to the current directory). Input bytes are snapshotted before the agent runs,
        /// so editing the original report during the run cannot weaken the gate.
        #[arg(long = "sarif", value_name = "FILE")]
        sarif: Vec<PathBuf>,
        /// Allow agent changes outside the prompt SCOPE (recorded as warnings, not a
        /// violation). Policy/baseline tampering and budgets stay enforced.
        #[arg(long = "allow-out-of-scope")]
        allow_out_of_scope: bool,
        /// Whole-run wall-clock budget in seconds; 0 disables it (default 1800)
        #[arg(long = "max-total-seconds", default_value_t = 1800.0, value_name = "SECS")]
        max_total_seconds: f64,
        /// Fail closed when a run changes more than this many files; 0 disables the cap (default 50)
        #[arg(long = "max-changed-files", default_value_t = 50, value_name = "N")]
        max_changed_files: usize,
        /// Explicit run id / directory name under .autoatlas/runs/ (never overwritten)
        #[arg(long, value_name = "RUN_ID")]
        id: Option<String>,
        /// Print run.json to stdout instead of the human summary
        #[arg(long)]
        json: bool,
    },
    /// Evidence-driven deterministic prompt draft (read-only by default; --write only drafts; --apply --expect-hash --yes activates one)
    AutoPrompt {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Draft id (default: auto-<first 12 hex of evidenceHash>)
        #[arg(long, value_name = "ID")]
        id: Option<String>,
        /// Emit the draft (or applied record) JSON on stdout
        #[arg(long)]
        json: bool,
        /// Write the draft to .autoatlas/auto/prompts/<ID>.md + <ID>.json only; active prompts are never touched and no agent runs
        #[arg(long)]
        write: bool,
        /// Activate an existing reviewed draft by copying it to .autoatlas/prompts/<ID>.md (requires --expect-hash and --yes; no agent runs)
        #[arg(long, value_name = "ID")]
        apply: Option<String>,
        /// Exact sha256 of the reviewed draft prompt; required with --apply
        #[arg(long = "expect-hash", value_name = "HASH")]
        expect_hash: Option<String>,
        /// Explicit human confirmation for --apply (writes the active prompt)
        #[arg(long)]
        yes: bool,
    },
    /// Approval-gated local auto rewrite: requires --approve ID:HASH matching both the current draft and its already-applied active prompt; local/isolated only
    AutoRewrite {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Explicit approval: <ID>:<HASH> where HASH is the exact current draft / active prompt sha256
        #[arg(long, value_name = "ID:HASH")]
        approve: String,
        /// Shell command for a local CLI coding agent; the prompt is written to stdin. Falls back to ATLAS_AGENT_CMD. The run is always isolated and never allowed out of SCOPE.
        #[arg(long = "agent-cmd", value_name = "SHELL_CMD")]
        agent_cmd: Option<String>,
        /// Maximum agent attempts (1..=5; default 2)
        #[arg(long = "max-attempts", default_value_t = 2)]
        max_attempts: usize,
        /// Whole-run wall-clock budget in seconds (must be > 0 and <= 3600; default 900)
        #[arg(long = "max-total-seconds", default_value_t = 900.0, value_name = "SECS")]
        max_total_seconds: f64,
        /// Fail closed when more than this many files change (1..=200; default 20)
        #[arg(long = "max-changed-files", default_value_t = 20, value_name = "N")]
        max_changed_files: usize,
        /// Also execute quality.yaml commands during preflight and every verification
        #[arg(long = "run-commands")]
        run_commands: bool,
        /// Print run.json to stdout instead of the human summary
        #[arg(long)]
        json: bool,
    },
    /// Auto-generate a task card and prompt
    Prompt {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        goal: String,
        #[arg(long = "module")]
        modules: Vec<String>,
        #[arg(long = "scope")]
        scopes: Vec<String>,
        #[arg(long)]
        id: Option<String>,
        #[arg(long = "max-context-chars")]
        max_context_chars: Option<usize>,
        #[arg(long)]
        print: bool,
    },
    /// Turn the current blocking Gate findings into a scoped fix prompt
    FixPrompt {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        id: Option<String>,
        #[arg(long = "max-context-chars")]
        max_context_chars: Option<usize>,
        #[arg(long)]
        print: bool,
        /// Also execute the external commands configured under `commands:` in quality.yaml
        /// before collecting blockers (default: static findings only).
        #[arg(long = "run-commands")]
        run_commands: bool,
        /// Import a SARIF 2.1.0 report and include its findings as blockers (repeatable;
        /// relative to the current directory).
        #[arg(long = "sarif", value_name = "FILE")]
        sarif: Vec<PathBuf>,
    },
    /// Write or update the AutoAtlas managed block in AGENTS.md, CLAUDE.md and .cursor/rules/autoatlas.mdc
    Link {
        /// Repository root (default: current directory). The directory must already exist.
        #[arg(value_name = "PATH")]
        path: Option<PathBuf>,
        /// Repository root as a named option (same as PATH; mutually exclusive with it)
        #[arg(long = "root", value_name = "DIR", conflicts_with = "path")]
        root: Option<PathBuf>,
        /// Preview would-create / would-append / would-replace; write nothing; exit 0
        #[arg(long, conflicts_with = "check")]
        dry_run: bool,
        /// CI mode: write nothing; exit 1 if any target would change, 0 when up to date, 2 on error
        #[arg(long)]
        check: bool,
        /// Print a JSON array of target results instead of the human-readable lines
        #[arg(long)]
        json: bool,
    },
    /// Start the local Atlas Studio graphical UI (JetBrains-style canvas)
    Studio {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long, default_value_t = 4317)]
        port: u16,
        /// Open the default browser at the Studio URL once the server is listening (browser Studio; no desktop shell needed)
        #[arg(long)]
        open: bool,
    },
    /// Run the stdio MCP server (tools: project map, graph, passport, gate, prompt)
    Mcp {
        #[arg(long, default_value = ".")]
        root: PathBuf,
    },
    /// Manage the frozen finding baseline
    Baseline {
        #[command(subcommand)]
        action: BaselineAction,
    },
    /// Print version
    Version,
}

#[derive(Subcommand)]
enum ProofAction {
    /// Generate an Ed25519 key pair: private-key JSON (secret, never printed) and public-key JSON
    Keygen {
        /// Private key JSON file to create (refuses to overwrite unless --force; keep it secret)
        #[arg(long, value_name = "FILE")]
        out: PathBuf,
        /// Public key JSON file to create (default: <private>.pub.json)
        #[arg(long = "public-out", value_name = "FILE")]
        public_out: Option<PathBuf>,
        /// Overwrite existing key files (default: refuse and exit 2)
        #[arg(long)]
        force: bool,
        /// Print a JSON summary (publicKey / keyId / file paths only; the private key is never printed)
        #[arg(long)]
        json: bool,
    },
    /// Sign a Change Proof's proofHash with an Ed25519 private key (the proof file itself is not modified)
    Sign {
        #[arg(value_name = "PROOF_JSON")]
        proof: PathBuf,
        /// Private key JSON created by `atlas proof keygen`
        #[arg(long, value_name = "FILE")]
        key: PathBuf,
        /// Signature JSON output (default: <PROOF_JSON>.sig.json)
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
        /// Print the signature JSON (same bytes as the written signature file) on stdout
        #[arg(long)]
        json: bool,
    },
    /// Verify a Change Proof's structure, internal consistency and self-integrity hash; optionally also verify an Ed25519 signature against an explicitly supplied public key
    /// (exit 0 valid, 1 invalid/tampered, 2 unreadable or usage error; read-only; a signature only proves possession of the private key for that proofHash)
    Verify {
        #[arg(value_name = "PROOF_JSON")]
        file: PathBuf,
        /// Signature JSON produced by `atlas proof sign` (requires --public-key; never trusts the key embedded in the signature)
        #[arg(long, value_name = "FILE", requires = "public_key")]
        signature: Option<PathBuf>,
        /// Explicit public key: public-key JSON file or 64 hex chars (required with --signature)
        #[arg(long = "public-key", value_name = "FILE|64HEX", requires = "signature")]
        public_key: Option<String>,
        /// Emit a machine-readable verification report on stdout
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum BaselineAction {
    /// Freeze current findings as baseline
    Set {
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Also freeze findings from these imported SARIF 2.1.0 files (repeatable).
        /// Command failures are never frozen: they describe the current run only.
        #[arg(long = "sarif", value_name = "FILE")]
        sarif: Vec<PathBuf>,
    },
    /// Show baseline size
    Status {
        #[arg(default_value = ".")]
        path: PathBuf,
    },
}

fn resolved(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

fn do_assess(root: &Path, no_baseline: bool, run_commands: bool, sarif: &[PathBuf]) -> Result<Assessment> {
    let config = load_config(root)?;
    let analysis = analyze_and_write(root, &config)?;
    let baseline = if no_baseline { None } else { load_baseline(root) };
    let options = AssessOptions { run_commands, sarif_files: sarif.to_vec() };
    let assessment = assess_repo_with_options(root, &analysis, &config, baseline.as_ref(), None, &options)?;
    write_assessment_artifacts(root, &assessment)?;
    Ok(assessment)
}

/// Extra text-mode lines for opt-in quality depth: executed command checks and imported SARIF files.
fn print_checks(a: &Assessment) {
    for c in &a.executed_checks {
        let exit = c.exit_code.map(|x| x.to_string()).unwrap_or_else(|| "n/a".to_string());
        println!(
            "  check {}: {} (exit {}, {} ms{})",
            c.id,
            c.status,
            exit,
            c.duration_ms,
            if c.required { "" } else { ", optional" }
        );
    }
    for src in &a.provenance.sarif_sources {
        println!("  sarif imported: {}", src);
    }
}

fn print_verdict(a: &Assessment, max_lines: usize) {
    println!("Verdict: {} 路 {} blocking 路 {} advisory 路 {} baseline", a.verdict, a.blocking_count, a.advisory_count, a.totals.existing_findings);
    for f in a.findings.iter().filter(|f| f.blocking).take(max_lines) {
        println!("  鉁?[{}] {}", f.rule_id, f.message);
    }
    if a.blocking_count > max_lines {
        println!("  鈥?{} more blocking findings; see passport", a.blocking_count - max_lines);
    }
}

fn run(cli: Cli) -> Result<i32> {
    match cli.command {
        Commands::Audit { path, json } => {
            let root = resolved(&path);
            // Same static assessment as `atlas gate` (baseline respected, commands
            // never executed unless asked — audit does not ask). do_assess also writes
            // the usual .autoatlas/ artifacts, exactly like gate/assess.
            let assessment = do_assess(&root, false, false, &[])?;
            let summary = autoatlas::audit::AuditSummary::from_assessment(&assessment);
            if json {
                println!("{}", summary.to_json());
            } else {
                print!("{}", summary.render_text());
            }
            Ok(summary.exit_code())
        }
        Commands::Evidence { path, json, out, run } => {
            let root = resolved(&path);
            // Read-only projection: reads existing artifacts only; never runs an
            // agent or configured commands and never writes assessment artifacts.
            let bundle = autoatlas::evidence::build_evidence(&root, run.as_deref())?;
            let pretty = autoatlas::evidence::to_pretty_json(&bundle)?;
            // --out is the only write this command can perform (explicit user target).
            if let Some(file) = out.as_ref() {
                if let Some(parent) = file.parent() {
                    if !parent.as_os_str().is_empty() {
                        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
                    }
                }
                fs::write(file, format!("{pretty}\n").as_bytes()).with_context(|| format!("writing {}", file.display()))?;
            }
            if json {
                println!("{pretty}");
            } else {
                print!("{}", autoatlas::evidence::render_text(&bundle));
            }
            // A reporter, not a gate: producing evidence is success (exit 0)
            // regardless of verdict. Input/IO problems bubble up as exit 2.
            Ok(0)
        }
        Commands::Proof { action, path, run, json, out } => {
            // Read-only projection of an existing rewrite run; the only write is the
            // explicit --out target. `verify` checks proof self-integrity only.
            match action {
                Some(ProofAction::Keygen { out, public_out, force, json }) => {
                    autoatlas::proof::run_keygen(&out, public_out.as_deref(), force, json)
                }
                Some(ProofAction::Sign { proof, key, out, json }) => {
                    autoatlas::proof::run_sign(&proof, &key, out.as_deref(), json)
                }
                Some(ProofAction::Verify { file, json, signature, public_key }) => {
                    // No signature flags -> the original self-integrity behavior/output.
                    autoatlas::proof::run_verify_signed(
                        &file,
                        json,
                        signature.as_deref(),
                        public_key.as_deref(),
                    )
                }
                None => {
                    let root = resolved(&path);
                    autoatlas::proof::run_create(
                        &root,
                        &autoatlas::proof::ProofOptions { run, json, out },
                    )
                }
            }
        }
        Commands::Badge { path, out, from_json } => {
            let input = match from_json {
                Some(src) => {
                    let bytes = if src == "-" {
                        let mut buf = Vec::new();
                        std::io::Read::read_to_end(&mut std::io::stdin(), &mut buf)
                            .context("reading audit JSON from stdin")?;
                        buf
                    } else {
                        fs::read(&src).with_context(|| format!("reading --from-json {}", src))?
                    };
                    // UTF-8 (optionally with BOM) or BOM-marked UTF-16: PowerShell 5.1
                    // redirection writes UTF-16, so `audit --json > audit.json` works too.
                    autoatlas::audit::badge_input_from_json_bytes(&bytes)?
                }
                None => {
                    let root = resolved(&path.unwrap_or_else(|| PathBuf::from(".")));
                    let assessment = do_assess(&root, false, false, &[])?;
                    autoatlas::audit::BadgeInput::from_assessment(&assessment)
                }
            };
            // A badge is a renderer, not a gate: producing the SVG is success (exit 0)
            // whatever the verdict says. Input/IO problems bubble up as exit 2.
            let svg = autoatlas::badge::render_badge(&input.verdict, input.blocking);
            match out {
                Some(file) => {
                    if let Some(parent) = file.parent() {
                        if !parent.as_os_str().is_empty() {
                            fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
                        }
                    }
                    fs::write(&file, svg.as_bytes()).with_context(|| format!("writing {}", file.display()))?;
                }
                None => {
                    use std::io::Write;
                    let stdout = std::io::stdout();
                    let mut handle = stdout.lock();
                    handle.write_all(svg.as_bytes())?;
                    handle.flush()?;
                }
            }
            Ok(0)
        }
        Commands::Version => {
            println!("autoatlas {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        Commands::Init { path, force } => {
            fs::create_dir_all(&path)?;
            let root = resolved(&path);
            let (written, p) = write_config_if_missing(&root, force)?;
            if written {
                println!("鉁?wrote {}", p.strip_prefix(&root).unwrap_or(&p).display());
                println!("next: atlas analyze .");
            } else {
                println!("鈥?{} already exists 鈥?left untouched (use --force to overwrite)", p.strip_prefix(&root).unwrap_or(&p).display());
            }
            Ok(0)
        }
        Commands::Analyze { path, json } => {
            let root = resolved(&path);
            let config = load_config(&root)?;
            let result = analyze_and_write(&root, &config)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&result)?);
            } else {
                let pm = &result.project_map;
                println!("AutoAtlas Analyze 鈥?{}", pm.repo_name);
                println!("  source files {} 路 modules {} 路 source LOC {} 路 tests {}", pm.stats.source_files, pm.stats.modules, pm.stats.loc, pm.stats.test_files);
                println!("  graph {} nodes / {} edges", result.graph.nodes.len(), result.graph.edges.len());
                println!("  languages: {}", pm.languages.iter().map(|(k, v)| format!("{} {}", k, v)).collect::<Vec<_>>().join(", "));
                println!("  written: .autoatlas/project.map.json, .autoatlas/dependency.graph.json, .autoatlas/report.md");
            }
            Ok(0)
        }
        Commands::Assess { path, no_baseline, json, run_commands, sarif } => {
            let root = resolved(&path);
            let a = do_assess(&root, no_baseline, run_commands, &sarif)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&a)?);
            } else {
                println!("AutoAtlas Assess 鈥?{}", a.repo_name);
                print_verdict(&a, 8);
                print_checks(&a);
                println!("  gates: {}", a.gates.iter().map(|g| format!("{}={}", g.id, g.status)).collect::<Vec<_>>().join(" 路 "));
                println!("  written: .autoatlas/assessment.json, .autoatlas/passport.md");
            }
            Ok(0)
        }
        Commands::Gate { path, no_baseline, quiet, run_commands, sarif } => {
            let root = resolved(&path);
            let a = do_assess(&root, no_baseline, run_commands, &sarif)?;
            if !quiet {
                println!("AutoAtlas Gate 鈥?{} @ {}", a.repo_name, a.commit.clone().unwrap_or_else(|| "working-tree".into()));
                print_verdict(&a, 10);
                print_checks(&a);
            }
            Ok(if a.verdict == "BLOCKED" || a.verdict == "UNKNOWN" { 1 } else { 0 })
        }
        Commands::Rewrite {
            path,
            agent_cmd,
            task,
            max_attempts,
            timeout_secs,
            in_place,
            no_baseline,
            run_commands,
            sarif,
            allow_out_of_scope,
            max_total_seconds,
            max_changed_files,
            id,
            json,
        } => {
            let root = resolved(&path);
            // CLI paths are relative to the invocation cwd (not the project root); resolve
            // them to absolute paths here so run_rewrite cannot mistake them for root-relative
            // Studio paths. Missing inputs are still rejected by run_rewrite (exit 2).
            let cwd = std::env::current_dir()?;
            let sarif_files: Vec<PathBuf> = sarif
                .into_iter()
                .map(|p| if p.is_absolute() { p } else { cwd.join(p) })
                .collect();
            let options = autoatlas::rewrite::RewriteOptions {
                agent_cmd,
                task,
                max_attempts,
                timeout_secs,
                in_place,
                no_baseline,
                run_commands,
                sarif_files,
                allow_out_of_scope,
                max_total_seconds,
                max_changed_files,
                id,
                json,
            };
            autoatlas::rewrite::run_rewrite(&root, &options)
        }
        Commands::AutoPrompt { path, id, json, write, apply, expect_hash, yes } => {
            let root = resolved(&path);
            autoatlas::auto_prompt::run_auto_prompt(
                &root,
                &autoatlas::auto_prompt::AutoPromptOptions { id, json, write, apply, expect_hash, yes },
            )
        }
        Commands::AutoRewrite { path, approve, agent_cmd, max_attempts, max_total_seconds, max_changed_files, run_commands, json } => {
            let root = resolved(&path);
            autoatlas::auto_prompt::run_auto_rewrite(
                &root,
                &autoatlas::auto_prompt::AutoRewriteOptions {
                    approve,
                    agent_cmd,
                    max_attempts,
                    max_total_seconds,
                    max_changed_files,
                    run_commands,
                    json,
                },
            )
        }
        Commands::Prompt { path, goal, modules, scopes, id, max_context_chars, print } => {
            let root = resolved(&path);
            let config = load_config(&root)?;
            let analysis = analyze_and_write(&root, &config)?;
            let generated = generate_prompt(&analysis, &config, &PromptOptions {
                goal,
                modules,
                scopes,
                id,
                max_context_chars,
                created_at: None,
            })?;
            let artifacts = write_prompt_artifacts(&root, &generated)?;
            if print {
                println!("{}", generated.prompt);
                return Ok(0);
            }
            let total: usize = generated.included.iter().map(|c| c.chars).sum();
            println!("AutoAtlas Prompt 鈥?{}", generated.id);
            println!("  {}", generated.title);
            println!("  scope: {} file(s) 路 context: {} file(s), {} chars", generated.scope.len(), generated.included.len(), total);
            println!("  task:     {}", artifacts.task_path.strip_prefix(&root).unwrap_or(&artifacts.task_path).display());
            println!("  prompt:   {}", artifacts.prompt_path.strip_prefix(&root).unwrap_or(&artifacts.prompt_path).display());
            println!("  manifest: {}", artifacts.manifest_path.strip_prefix(&root).unwrap_or(&artifacts.manifest_path).display());
            println!("  tip: use --print to print the prompt, then paste it into your coding agent.");
            Ok(0)
        }
        Commands::FixPrompt { path, id, max_context_chars, print, run_commands, sarif } => {
            let root = resolved(&path);
            let config = load_config(&root)?;
            let analysis = analyze_and_write(&root, &config)?;
            let baseline = load_baseline(&root);
            // Same opt-in quality depth as `atlas assess` / `atlas gate`: default remains
            // static-only, while --run-commands and --sarif can add command/SARIF blockers
            // to the fix prompt.
            let options = AssessOptions { run_commands, sarif_files: sarif };
            let assessment = assess_repo_with_options(&root, &analysis, &config, baseline.as_ref(), None, &options)?;
            write_assessment_artifacts(&root, &assessment)?;
            let generated = generate_fix_prompt(&analysis, &assessment, &config, id, max_context_chars, None)?;
            let artifacts = write_prompt_artifacts(&root, &generated)?;
            if print {
                println!("{}", generated.prompt);
                return Ok(0);
            }
            println!("AutoAtlas Fix Prompt — {}", generated.id);
            println!("  {} blocking finding(s) → {} scope file(s)", assessment.blocking_count, generated.scope.len());
            println!("  task:     {}", artifacts.task_path.strip_prefix(&root).unwrap_or(&artifacts.task_path).display());
            println!("  prompt:   {}", artifacts.prompt_path.strip_prefix(&root).unwrap_or(&artifacts.prompt_path).display());
            println!("  manifest: {}", artifacts.manifest_path.strip_prefix(&root).unwrap_or(&artifacts.manifest_path).display());
            Ok(0)
        }
        Commands::Link { path, root, dry_run, check, json } => {
            let target_root = root.or(path).unwrap_or_else(|| PathBuf::from("."));
            let root = resolved(&target_root);
            let options = LinkOptions { dry_run, check, json };
            Ok(run_link(&root, &options))
        }
        Commands::Studio { path, port, open } => {
            let root = resolved(&path);
            autoatlas::studio::serve_with_options(&root, port, open)?;
            Ok(0)
        }
        Commands::Mcp { root } => {
            let r = resolved(&root);
            autoatlas::mcp::serve(&r)?;
            Ok(0)
        }
        Commands::Baseline { action } => match action {
            BaselineAction::Set { path, sarif } => {
                let root = resolved(&path);
                let config = load_config(&root)?;
                let analysis = analyze_and_write(&root, &config)?;
                // Command gates are intentionally not run for `baseline set`: command failures
                // are run-local outcomes and are never eligible for baseline suppression.
                let options = AssessOptions { run_commands: false, sarif_files: sarif };
                let fresh = assess_repo_with_options(&root, &analysis, &config, None, None, &options)?;
                let fps: Vec<String> = fresh.findings.iter().map(|f| f.fingerprint.clone()).collect();
                let p = write_baseline(&root, &fps)?;
                println!("Baseline set: {} fingerprint(s) 鈫?{}", fresh.findings.len(), p.strip_prefix(&root).unwrap_or(&p).display());
                println!("Future gates treat these as existing and don't block on them.");
                Ok(0)
            }
            BaselineAction::Status { path } => {
                let root = resolved(&path);
                match load_baseline(&root) {
                    Some(b) => println!("Baseline: {} fingerprint(s) at .autoatlas/baseline.json.", b.len()),
                    None => println!("No baseline at .autoatlas/baseline.json."),
                }
                Ok(0)
            }
        },
    }
}

fn main() {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("error: {:#}", e);
            std::process::exit(2);
        }
    }
}

