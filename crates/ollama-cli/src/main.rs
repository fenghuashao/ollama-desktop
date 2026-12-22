use std::io::{IsTerminal, Read, Write};

use clap::{Args, Parser, Subcommand};
use ollama_core::config;
use ollama_core::session::SessionStore;
use ollama_core::types::ChatMessage;
use ollama_core::{service, CoreError, OllamaClient};
use serde::Serialize;
use serde_json::{json, Value};

mod mcp;

#[derive(Parser, Debug)]
#[command(
    name = "ollama-desktop",
    version,
    about = "Ollama Desktop CLI - manage local LLM models, chat, and expose tools to AI agents",
    long_about = None
)]
struct Cli {
    /// Ollama API base URL (overrides config and OLLAMA_DESKTOP_HOST)
    #[arg(long, global = true)]
    host: Option<String>,

    /// Print machine-readable JSON ({"ok":true,"data":...})
    #[arg(long, global = true)]
    json: bool,

    /// Suppress human-readable chatter
    #[arg(long, short, global = true)]
    quiet: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Show whether Ollama is reachable, its version and compatibility
    Status,

    /// Manage models stored by Ollama
    Models {
        #[command(subcommand)]
        cmd: ModelsCmd,
    },

    /// Chat with a model (prompt arg, piped stdin, or interactive mode)
    Chat(ChatArgs),

    /// Manage saved chat sessions
    Sessions {
        #[command(subcommand)]
        cmd: SessionsCmd,
    },

    /// Control the local `ollama` service process
    Service {
        #[command(subcommand)]
        cmd: ServiceCmd,
    },

    /// Read or update settings
    Config {
        #[command(subcommand)]
        cmd: ConfigCmd,
    },

    /// Start a stdio MCP (Model Context Protocol) server for AI agents
    Mcp,

    /// Print version information
    Version,
}

#[derive(Subcommand, Debug)]
enum ModelsCmd {
    /// List locally available models
    List,
    /// Show details of a model (modelfile, template, parameters...)
    Show { name: String },
    /// Pull a model from the Ollama registry
    Pull { name: String },
    /// Delete a local model
    #[command(alias = "delete")]
    Rm { name: String },
    /// Copy a model to a new name
    Cp { source: String, destination: String },
    /// List models currently loaded in memory
    Ps,
    /// Load a model into memory
    Start { name: String },
    /// Unload a model from memory
    Stop { name: String },
}

#[derive(Args, Debug, Clone)]
struct ChatArgs {
    /// Prompt text. Omit to read stdin, or to start an interactive session on a TTY
    prompt: Vec<String>,

    /// Model name. Defaults to the first locally available model
    #[arg(long, short)]
    model: Option<String>,

    /// Continue (or create) a session by id
    #[arg(long, short)]
    session: Option<String>,

    /// System prompt
    #[arg(long)]
    system: Option<String>,

    /// Disable token streaming
    #[arg(long)]
    no_stream: bool,

    /// Sampling temperature
    #[arg(long)]
    temperature: Option<f32>,

    /// Context window size (num_ctx)
    #[arg(long)]
    num_ctx: Option<u32>,
}

#[derive(Subcommand, Debug)]
enum SessionsCmd {
    /// List saved sessions
    List,
    /// Show a session with its messages
    Show { id: String },
    /// Delete a session
    Rm { id: String },
}

#[derive(Subcommand, Debug)]
enum ServiceCmd {
    /// Check whether an ollama process is running
    Check,
    /// Start `ollama serve` in the background
    Start,
    /// Stop the running ollama process
    Stop,
}

#[derive(Subcommand, Debug)]
enum ConfigCmd {
    /// Print current settings
    Get,
    /// Set a setting: ollamaHost, theme, fontSize, autoCheckUpdates, showTimestamp, compatibilityCheckInterval, proxyMode
    Set { key: String, value: String },
    /// Print the config file path
    Path,
}

struct Ctx {
    json: bool,
    quiet: bool,
    host: String,
}

impl Ctx {
    fn client(&self) -> Result<OllamaClient, CoreError> {
        OllamaClient::new(&self.host)
    }

    fn ok<T: Serialize>(&self, data: T) {
        if self.json {
            println!("{}", json!({ "ok": true, "data": data }));
        }
    }

    fn note(&self, msg: &str) {
        if !self.quiet {
            eprintln!("{msg}");
        }
    }
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let ctx = Ctx {
        json: cli.json,
        quiet: cli.quiet,
        host: config::resolve_host(cli.host.as_deref()),
    };

    let result = match &cli.command {
        Command::Mcp => {
            let server = mcp::McpServer::new(ctx.host.clone());
            // MCP is a long-running blocking loop; run it on a dedicated thread.
            let handle = std::thread::spawn(move || server.run());
            match handle.join() {
                Ok(r) => r.map_err(CoreError::Io),
                Err(_) => Err(CoreError::InvalidInput("mcp thread panicked".into())),
            }
        }
        other => run_command(&ctx, other).await,
    };

    if let Err(err) = result {
        if ctx.json {
            println!(
                "{}",
                json!({ "ok": false, "error": { "code": err.code(), "message": err.to_string() } })
            );
        } else {
            eprintln!("error: {err}");
        }
        std::process::exit(err.exit_code());
    }
}

async fn run_command(ctx: &Ctx, command: &Command) -> Result<(), CoreError> {
    match command {
        Command::Status => cmd_status(ctx).await,
        Command::Models { cmd } => cmd_models(ctx, cmd).await,
        Command::Chat(args) => cmd_chat(ctx, args.clone()).await,
        Command::Sessions { cmd } => cmd_sessions(ctx, cmd),
        Command::Service { cmd } => cmd_service(ctx, cmd),
        Command::Config { cmd } => cmd_config(ctx, cmd),
        Command::Version => cmd_version(ctx),
        Command::Mcp => unreachable!(),
    }
}

fn cmd_version(ctx: &Ctx) -> Result<(), CoreError> {
    let info = json!({
        "name": "ollama-desktop",
        "version": env!("CARGO_PKG_VERSION"),
        "host": ctx.host,
    });
    if ctx.json {
        ctx.ok(&info);
    } else {
        println!("ollama-desktop {}", env!("CARGO_PKG_VERSION"));
    }
    Ok(())
}

async fn cmd_status(ctx: &Ctx) -> Result<(), CoreError> {
    let client = ctx.client()?;
    let status = client.status().await;
    let process_running = service::check_process();
    if ctx.json {
        ctx.ok(json!({
            "running": status.is_running,
            "processRunning": process_running,
            "version": status.version,
            "compatibility": status.compatibility,
            "supportedFeatures": status.supported_features,
            "host": ctx.host,
            "lastChecked": status.last_checked,
        }));
    } else {
        println!("host:          {}", ctx.host);
        println!(
            "api reachable: {}",
            if status.is_running { "yes" } else { "no" }
        );
        println!(
            "process alive: {}",
            if process_running { "yes" } else { "no" }
        );
        println!("version:       {}", status.version);
        println!("compatibility: {:?}", status.compatibility);
        if !status.supported_features.is_empty() {
            println!("features:      {}", status.supported_features.join(", "));
        }
    }
    Ok(())
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    format!("{:.2} {}", v, UNITS[i])
}

async fn cmd_models(ctx: &Ctx, cmd: &ModelsCmd) -> Result<(), CoreError> {
    let client = ctx.client()?;
    match cmd {
        ModelsCmd::List => {
            let models = client.list_models().await?;
            if ctx.json {
                ctx.ok(&models);
            } else if models.is_empty() {
                println!("no models found");
            } else {
                for m in &models {
                    println!(
                        "{:<28} {:>10}  {}  {}",
                        m.name,
                        human_size(m.size),
                        m.details.parameter_size,
                        m.details.quantization_level
                    );
                }
            }
        }
        ModelsCmd::Ps => {
            let running = client.list_running().await?;
            if ctx.json {
                ctx.ok(&running);
            } else if running.is_empty() {
                println!("no models loaded");
            } else {
                for m in &running {
                    println!(
                        "{:<28} {:>10}  {}",
                        m.name,
                        human_size(m.size),
                        m.expires_at.clone().unwrap_or_default()
                    );
                }
            }
        }
        ModelsCmd::Show { name } => {
            let info = client.show_model(name).await?;
            if ctx.json {
                ctx.ok(&info);
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&info).unwrap_or_default()
                );
            }
        }
        ModelsCmd::Pull { name } => {
            let mut last = 0u64;
            client
                .pull_model(name, |p| {
                    if let (Some(total), Some(done)) = (p.total, p.completed) {
                        let pc = done.saturating_mul(100).checked_div(total).unwrap_or(0);
                        if pc >= last + 10 || pc == 100 {
                            last = pc;
                            ctx.note(&format!("{} {}%", p.status, pc));
                        }
                    } else {
                        ctx.note(&p.status);
                    }
                })
                .await?;
            if ctx.json {
                ctx.ok(json!({ "name": name, "status": "pulled" }));
            } else if !ctx.quiet {
                println!("pulled {name}");
            }
        }
        ModelsCmd::Rm { name } => {
            client.delete_model(name).await?;
            if ctx.json {
                ctx.ok(json!({ "name": name, "deleted": true }));
            } else {
                println!("deleted {name}");
            }
        }
        ModelsCmd::Cp {
            source,
            destination,
        } => {
            client.copy_model(source, destination).await?;
            if ctx.json {
                ctx.ok(json!({ "source": source, "destination": destination, "copied": true }));
            } else {
                println!("copied {source} -> {destination}");
            }
        }
        ModelsCmd::Start { name } => {
            client.start_model(name).await?;
            if ctx.json {
                ctx.ok(json!({ "name": name, "loaded": true }));
            } else {
                println!("loaded {name}");
            }
        }
        ModelsCmd::Stop { name } => {
            client.stop_model(name).await?;
            if ctx.json {
                ctx.ok(json!({ "name": name, "unloaded": true }));
            } else {
                println!("unloaded {name}");
            }
        }
    }
    Ok(())
}

async fn resolve_model(
    client: &OllamaClient,
    requested: Option<&str>,
    session_id: Option<&str>,
) -> Result<String, CoreError> {
    if let Some(m) = requested {
        if !m.is_empty() {
            return Ok(m.to_string());
        }
    }
    if let Some(id) = session_id {
        let store = SessionStore::load();
        if let Some(s) = store.find(id) {
            if !s.model.is_empty() {
                return Ok(s.model.clone());
            }
        }
    }
    let models = client.list_models().await?;
    models.first().map(|m| m.name.clone()).ok_or_else(|| {
        CoreError::InvalidInput(
            "no local models found; run `ollama-desktop models pull <name>` first".into(),
        )
    })
}

fn chat_options(args: &ChatArgs) -> Option<Value> {
    let mut map = serde_json::Map::new();
    if let Some(t) = args.temperature {
        map.insert("temperature".into(), json!(t));
    }
    if let Some(c) = args.num_ctx {
        map.insert("num_ctx".into(), json!(c));
    }
    if map.is_empty() {
        None
    } else {
        Some(Value::Object(map))
    }
}

async fn cmd_chat(ctx: &Ctx, args: ChatArgs) -> Result<(), CoreError> {
    let client = ctx.client()?;
    let model = resolve_model(&client, args.model.as_deref(), args.session.as_deref()).await?;

    let prompt_text = if !args.prompt.is_empty() {
        Some(args.prompt.join(" "))
    } else if !std::io::stdin().is_terminal() {
        let mut buf = String::new();
        std::io::stdin().read_to_string(&mut buf).ok();
        let t = buf.trim().to_string();
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    } else {
        None
    };

    let mut store = SessionStore::load();

    let Some(prompt) = prompt_text else {
        return interactive(ctx, &client, &model, &args, &mut store).await;
    };

    let mut messages: Vec<ChatMessage> = Vec::new();
    if let Some(sys) = &args.system {
        messages.push(ChatMessage::system(sys));
    }
    if let Some(id) = &args.session {
        if let Some(s) = store.find(id) {
            for m in &s.messages {
                messages.push(ChatMessage {
                    role: m.role.clone(),
                    content: m.content.clone(),
                    images: None,
                });
            }
        }
    }
    messages.push(ChatMessage::user(&prompt));

    let options = chat_options(&args);
    let content = if ctx.json || args.no_stream {
        let resp = client
            .chat_with(&model, &messages, options.as_ref())
            .await?;
        resp.message.content
    } else {
        let full = client
            .chat_stream_with(&model, &messages, options.as_ref(), |chunk| {
                print!("{chunk}");
                let _ = std::io::stdout().flush();
            })
            .await?;
        println!();
        full
    };

    if let Some(id) = &args.session {
        store.push_message(id, &model, "user", &prompt);
        store.push_message(id, &model, "assistant", &content);
        store.save().map_err(CoreError::Io)?;
    }

    if ctx.json {
        ctx.ok(json!({ "model": model, "content": content, "session": args.session }));
    }
    Ok(())
}

async fn interactive(
    ctx: &Ctx,
    client: &OllamaClient,
    model: &str,
    args: &ChatArgs,
    store: &mut SessionStore,
) -> Result<(), CoreError> {
    let mut history: Vec<ChatMessage> = Vec::new();
    if let Some(sys) = &args.system {
        history.push(ChatMessage::system(sys));
    }
    if let Some(id) = &args.session {
        if let Some(s) = store.find(id) {
            for m in &s.messages {
                history.push(ChatMessage {
                    role: m.role.clone(),
                    content: m.content.clone(),
                    images: None,
                });
            }
        }
    }

    if !ctx.json {
        println!("chatting with {model} (type /exit to quit)");
    }
    let stdin = std::io::stdin();
    loop {
        if !ctx.json {
            print!("> ");
            let _ = std::io::stdout().flush();
        }
        let mut line = String::new();
        if stdin.read_line(&mut line).map_err(CoreError::Io)? == 0 {
            break;
        }
        let text = line.trim().to_string();
        if text.is_empty() {
            continue;
        }
        if text == "/exit" || text == "/quit" {
            break;
        }
        history.push(ChatMessage::user(&text));
        let options = chat_options(args);
        let content = if ctx.json {
            client
                .chat_with(model, &history, options.as_ref())
                .await?
                .message
                .content
        } else {
            let full = client
                .chat_stream_with(model, &history, options.as_ref(), |chunk| {
                    print!("{chunk}");
                    let _ = std::io::stdout().flush();
                })
                .await?;
            println!();
            full
        };
        history.push(ChatMessage::assistant(&content));
        if let Some(id) = &args.session {
            store.push_message(id, model, "user", &text);
            store.push_message(id, model, "assistant", &content);
            store.save().map_err(CoreError::Io)?;
        }
        if ctx.json {
            ctx.ok(json!({ "model": model, "content": content, "session": args.session }));
        }
    }
    Ok(())
}

fn cmd_sessions(ctx: &Ctx, cmd: &SessionsCmd) -> Result<(), CoreError> {
    let mut store = SessionStore::load();
    match cmd {
        SessionsCmd::List => {
            if ctx.json {
                ctx.ok(&store.sessions);
            } else if store.sessions.is_empty() {
                println!("no sessions");
            } else {
                for s in &store.sessions {
                    println!(
                        "{:<24} {:<24} {} messages  {}",
                        s.id,
                        s.title,
                        s.messages.len(),
                        s.model
                    );
                }
            }
        }
        SessionsCmd::Show { id } => {
            let s = store
                .find(id)
                .ok_or_else(|| CoreError::InvalidInput(format!("session not found: {id}")))?;
            if ctx.json {
                ctx.ok(s);
            } else {
                println!("{}", serde_json::to_string_pretty(s).unwrap_or_default());
            }
        }
        SessionsCmd::Rm { id } => {
            if !store.remove(id) {
                return Err(CoreError::InvalidInput(format!("session not found: {id}")));
            }
            store.save().map_err(CoreError::Io)?;
            if ctx.json {
                ctx.ok(json!({ "id": id, "deleted": true }));
            } else {
                println!("deleted session {id}");
            }
        }
    }
    Ok(())
}

fn cmd_service(ctx: &Ctx, cmd: &ServiceCmd) -> Result<(), CoreError> {
    match cmd {
        ServiceCmd::Check => {
            let running = service::check_process();
            if ctx.json {
                ctx.ok(json!({ "processRunning": running }));
            } else {
                println!("{}", if running { "running" } else { "not running" });
            }
        }
        ServiceCmd::Start => {
            service::start_service()?;
            if ctx.json {
                ctx.ok(json!({ "started": true }));
            } else {
                println!("started ollama serve");
            }
        }
        ServiceCmd::Stop => {
            service::stop_service()?;
            if ctx.json {
                ctx.ok(json!({ "stopped": true }));
            } else {
                println!("stopped ollama");
            }
        }
    }
    Ok(())
}

fn cmd_config(ctx: &Ctx, cmd: &ConfigCmd) -> Result<(), CoreError> {
    match cmd {
        ConfigCmd::Path => {
            let p = config::config_path();
            if ctx.json {
                ctx.ok(json!({ "path": p.display().to_string(), "directory": config::config_dir().display().to_string() }));
            } else {
                println!("{}", p.display());
            }
        }
        ConfigCmd::Get => {
            let s = config::load();
            if ctx.json {
                ctx.ok(&s);
            } else {
                println!("{}", serde_json::to_string_pretty(&s).unwrap_or_default());
            }
        }
        ConfigCmd::Set { key, value } => {
            let mut s = config::load();
            config::apply_setting(&mut s, key, value)?;
            config::save(&s).map_err(CoreError::Io)?;
            if ctx.json {
                ctx.ok(&s);
            } else {
                println!("updated {key}");
            }
        }
    }
    Ok(())
}

#[allow(dead_code)]
fn _assert_value(_: Value) {}
