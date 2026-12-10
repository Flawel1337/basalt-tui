//! basalt-tui entry: CLI args, terminal setup, event loop, pollers, actions.

use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use basalt_tui::api::BasaltClient;
use basalt_tui::config;
use basalt_tui::state::{App, Instance, PollMsg};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

const USAGE: &str = "basalt-tui [--url URL] [--key-file PATH] [--interval SECS] [--config PATH]";

struct Args {
    config: std::path::PathBuf,
    url: Option<String>,
    key_file: Option<String>,
    interval: Option<f64>,
}

fn parse_args() -> Result<Args> {
    let mut args = Args {
        config: config::default_config_path(),
        url: None,
        key_file: None,
        interval: None,
    };
    let mut argv = std::env::args().skip(1);
    while let Some(a) = argv.next() {
        match a.as_str() {
            "--url" => args.url = Some(argv.next().context("--url needs a value")?),
            "--key-file" => args.key_file = Some(argv.next().context("--key-file needs a value")?),
            "--interval" => {
                let v = argv.next().context("--interval needs a value")?;
                args.interval = Some(
                    v.parse::<f64>()
                        .with_context(|| format!("--interval must be a number of secs: {v}"))?,
                );
            }
            "--config" => {
                let p = argv.next().context("--config needs a value")?;
                args.config = p.into();
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => anyhow::bail!("unknown argument: {other}\n{USAGE}"),
        }
    }
    Ok(args)
}

/// Spawn one poller task per instance. Active instances get full `/metrics`
/// (+ `/slots`, `/api/logs`) every `interval`; idle ones get cheap `/health`
/// at 10 s. Failures back off 1 s doubling to a 10 s cap.
#[allow(clippy::too_many_arguments)]
fn spawn_poller(
    idx: usize,
    url: String,
    auth: Option<String>,
    interval: Duration,
    tx: tokio::sync::mpsc::UnboundedSender<PollMsg>,
    mut refresh_rx: tokio::sync::mpsc::UnboundedReceiver<()>,
    mut active_rx: tokio::sync::watch::Receiver<usize>,
) {
    tokio::spawn(async move {
        let client = match BasaltClient::new(&url, auth) {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(PollMsg::Failed(idx, format!("bad client: {e}")));
                return;
            }
        };
        let mut backoff = Duration::from_secs(1);
        let mut delay = interval;
        loop {
            tokio::select! {
                _ = tokio::time::sleep(delay) => {}
                _ = refresh_rx.recv() => {}
            }
            let is_active = *active_rx.borrow_and_update() == idx;
            let ok = if is_active {
                match client.metrics().await {
                    Ok(v) => {
                        let _ = tx.send(PollMsg::Metrics(idx, v));
                        if let Ok(v) = client.slots().await {
                            let _ = tx.send(PollMsg::Slots(idx, v));
                        }
                        if let Ok(v) = client.logs(150).await {
                            let _ = tx.send(PollMsg::Logs(idx, v));
                        }
                        true
                    }
                    Err(e) => {
                        let _ = tx.send(PollMsg::Failed(idx, e.to_string()));
                        false
                    }
                }
            } else {
                match client.health().await {
                    Ok(v) => {
                        let _ = tx.send(PollMsg::Health(idx, v));
                        true
                    }
                    Err(e) => {
                        let _ = tx.send(PollMsg::Failed(idx, e.to_string()));
                        false
                    }
                }
            };
            if ok {
                delay = interval;
                backoff = Duration::from_secs(1);
            } else {
                delay = backoff;
                backoff = (backoff * 2).min(Duration::from_secs(10));
            }
        }
    });
}

fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e:#}");
            std::process::exit(2);
        }
    };

    let cfg = match config::load(&args.config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e:#}");
            std::process::exit(2);
        }
    };

    // Resolve instances (CLI overrides apply to the first instance).
    let mut instances = Vec::new();
    for (i, ic) in cfg.instances.iter().enumerate() {
        let ic = ic.clone();
        let (url, key_file) = if i == 0 {
            (
                args.url.clone().unwrap_or_else(|| ic.url.clone()),
                args.key_file.clone().or_else(|| ic.key.clone()),
            )
        } else {
            (ic.url.clone(), ic.key.clone())
        };
        let auth = match config::resolve_key(key_file.as_deref()) {
            Ok(k) => k,
            Err(e) => {
                eprintln!("warning: {} — {e:#}", ic.name);
                None
            }
        };
        instances.push((Instance::new(ic.name, url), auth));
    }

    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("failed to start tokio runtime: {e}");
            std::process::exit(2);
        }
    };
    rt.block_on(run(instances, args.interval.unwrap_or(1.0), cfg.map_glyphs))
        .unwrap_or_else(|e| {
            // Best effort: terminal may still be in raw mode.
            let _ = terminal::disable_raw_mode();
            let _ = crossterm::execute!(std::io::stdout(), LeaveAlternateScreen);
            eprintln!("{e:#}");
            std::process::exit(1);
        });
}

async fn run(
    instances: Vec<(Instance, Option<String>)>,
    interval_secs: f64,
    map_glyphs: basalt_tui::ui::widgets::MapGlyphs,
) -> Result<()> {
    let interval = Duration::from_secs_f64(interval_secs.max(0.1));

    // Terminal setup.
    terminal::enable_raw_mode().context("enabling raw mode")?;
    let mut stdout = std::io::stdout();
    crossterm::execute!(stdout, EnterAlternateScreen).context("entering alternate screen")?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).context("creating terminal")?;
    terminal.hide_cursor().ok();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<PollMsg>();
    let (active_tx, active_rx) = tokio::sync::watch::channel(0usize);

    let mut apps = Vec::new();
    let mut auths = Vec::new();
    for (inst, auth) in instances {
        apps.push(inst);
        auths.push(auth);
    }
    let mut app = App::new(apps);
    app.map_glyphs = map_glyphs;

    // Spawn pollers + refresh channels.
    let mut refresh_txs = Vec::new();
    for (idx, (inst, auth)) in app.instances.iter().zip(auths.iter()).enumerate() {
        let (rtx, rrx) = tokio::sync::mpsc::unbounded_channel();
        refresh_txs.push(rtx);
        spawn_poller(
            idx,
            inst.url.clone(),
            auth.clone(),
            interval,
            tx.clone(),
            rrx,
            active_rx.clone(),
        );
    }
    let mut last_tick = Instant::now();
    let result = loop {
        // Drain poll messages.
        while let Ok(msg) = rx.try_recv() {
            match msg {
                PollMsg::Metrics(i, v) => app.apply_metrics(i, &v),
                PollMsg::Slots(i, v) => app.apply_slots(i, &v),
                PollMsg::Logs(i, v) => app.apply_logs(i, &v),
                PollMsg::Health(i, v) => app.apply_health(i, &v),
                PollMsg::Failed(i, e) => app.mark_failed(i, &e),
                PollMsg::ActionDone(i, msg, ok) => app.action_done(i, &msg, ok),
            }
            app.dirty = true;
        }

        // Periodic redraw (~4 Hz) so clocks/uptime stay fresh even when idle.
        if last_tick.elapsed() >= Duration::from_millis(250) {
            app.dirty = true;
            last_tick = Instant::now();
        }

        if app.dirty && !app.frozen {
            if let Err(e) = terminal.draw(|f| basalt_tui::ui::draw(&mut app, f)) {
                break Err(e).context("drawing frame");
            }
            app.dirty = false;
        }

        // Keyboard input.
        if event::poll(Duration::from_millis(50)).context("polling events")? {
            match event::read().context("reading event")? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    if app.filtering {
                        match key.code {
                            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                                break Ok(());
                            }
                            KeyCode::Char(c) => {
                                app.filter.push(c);
                                app.dirty = true;
                            }
                            KeyCode::Backspace => {
                                app.filter.pop();
                                app.dirty = true;
                            }
                            KeyCode::Enter | KeyCode::Esc => {
                                app.filtering = false;
                                app.dirty = true;
                            }
                            _ => {}
                        }
                        continue;
                    }
                    match key.code {
                        KeyCode::Char('q') => break Ok(()),
                        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                            break Ok(());
                        }
                        KeyCode::Tab => {
                            app.cycle_instance(1);
                            let _ = active_tx.send(app.active);
                        }
                        KeyCode::BackTab => {
                            app.cycle_instance(-1);
                            let _ = active_tx.send(app.active);
                        }
                        // Tab navigation: `1`–`4` jump to the drill-downs.
                        KeyCode::Char(c @ '1'..='4') => {
                            if let Some(v) = basalt_tui::state::view_for_digit(c) {
                                app.view = v;
                                app.dirty = true;
                            }
                        }
                        KeyCode::Char('u') => {
                            let idx = app.active;
                            let loaded = app.instances[idx].loaded.unwrap_or(false);
                            let (what, msg) = if loaded {
                                (ActionKind::Unload, "Unloading...")
                            } else {
                                (ActionKind::Load, "Loading...")
                            };
                            app.status = Some(msg.to_string());
                            app.dirty = true;
                            spawn_action_typed(
                                idx,
                                app.instances[idx].url.clone(),
                                auths[idx].clone(),
                                what,
                                tx.clone(),
                            );
                        }
                        KeyCode::Char('x') => {
                            let idx = app.active;
                            app.status = Some("Evicting conversation cache...".into());
                            app.dirty = true;
                            spawn_action_typed(
                                idx,
                                app.instances[idx].url.clone(),
                                auths[idx].clone(),
                                ActionKind::Clear,
                                tx.clone(),
                            );
                        }
                        KeyCode::Char('b') => {
                            let url = app.instances[app.active].url.clone();
                            open_browser(&url);
                            app.status = Some(format!("Opened {url} in browser"));
                            app.dirty = true;
                        }
                        KeyCode::Char(' ') => {
                            app.frozen = !app.frozen;
                            app.dirty = true;
                        }
                        KeyCode::Char('r') => {
                            let _ = refresh_txs[app.active].send(());
                            app.status = Some("Refreshing...".into());
                            app.dirty = true;
                        }
                        KeyCode::Char('t') => app.next_theme(),
                        KeyCode::Char('?') => {
                            app.help = !app.help;
                            app.dirty = true;
                        }
                        KeyCode::Char('/') => {
                            app.filtering = true;
                            app.dirty = true;
                        }
                        KeyCode::Char('w') if app.view == basalt_tui::state::View::Logs => {
                            app.log_filter = match app.log_filter {
                                basalt_tui::state::LogFilter::All => {
                                    basalt_tui::state::LogFilter::Warnings
                                }
                                basalt_tui::state::LogFilter::Warnings => {
                                    basalt_tui::state::LogFilter::All
                                }
                            };
                            app.dirty = true;
                        }
                        // r6/r13: list scrolling — the window moves against
                        // the capped retained buffer; the renderer clamps the
                        // offset to the visible viewport. On the Logs tab the
                        // same keys drive the logs-stream scroll window; on
                        // every other tab they drive the requests table (r6
                        // precedent), so the scroll keys stay uniform.
                        KeyCode::Up => match app.view {
                            basalt_tui::state::View::Logs => app.scroll_logs(-1),
                            _ => app.scroll_requests(-1),
                        },
                        KeyCode::Down => match app.view {
                            basalt_tui::state::View::Logs => app.scroll_logs(1),
                            _ => app.scroll_requests(1),
                        },
                        KeyCode::PageUp => match app.view {
                            basalt_tui::state::View::Logs => {
                                app.scroll_logs(-(basalt_tui::state::LOG_PAGE as isize))
                            }
                            _ => app.scroll_requests(-(basalt_tui::state::REQ_PAGE as isize)),
                        },
                        KeyCode::PageDown => match app.view {
                            basalt_tui::state::View::Logs => {
                                app.scroll_logs(basalt_tui::state::LOG_PAGE as isize)
                            }
                            _ => app.scroll_requests(basalt_tui::state::REQ_PAGE as isize),
                        },
                        KeyCode::Home => match app.view {
                            basalt_tui::state::View::Logs => app.scroll_logs_top(),
                            _ => app.scroll_requests_top(),
                        },
                        KeyCode::End => match app.view {
                            basalt_tui::state::View::Logs => app.scroll_logs_bottom(),
                            _ => app.scroll_requests_bottom(),
                        },
                        _ => {}
                    }
                }
                Event::Resize(_, _) => app.dirty = true,
                _ => {}
            }
        }
    };

    // Terminal teardown (always).
    terminal.show_cursor().ok();
    crossterm::execute!(std::io::stdout(), LeaveAlternateScreen).ok();
    terminal::disable_raw_mode().ok();
    result
}

#[derive(Clone, Copy)]
enum ActionKind {
    Load,
    Unload,
    Clear,
}

fn spawn_action_typed(
    idx: usize,
    url: String,
    auth: Option<String>,
    what: ActionKind,
    tx: tokio::sync::mpsc::UnboundedSender<PollMsg>,
) {
    tokio::spawn(async move {
        let client = match BasaltClient::new(&url, auth) {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(PollMsg::ActionDone(
                    idx,
                    format!("client init failed: {e}"),
                    false,
                ));
                return;
            }
        };
        let res = match what {
            ActionKind::Load => client.load().await.map(|_| "Loaded".to_string()),
            ActionKind::Unload => client.unload().await.map(|_| "Unloaded".to_string()),
            ActionKind::Clear => client
                .clear_monitor()
                .await
                .map(|_| "Cache evicted".to_string()),
        };
        match res {
            Ok(msg) => {
                let _ = tx.send(PollMsg::ActionDone(idx, msg, true));
            }
            Err(e) => {
                let _ = tx.send(PollMsg::ActionDone(
                    idx,
                    format!("Action failed: {e}"),
                    false,
                ));
            }
        }
    });
}

/// Best-effort "open URL in browser" (xdg-open, then open).
fn open_browser(url: &str) {
    for prog in ["xdg-open", "open"] {
        if std::process::Command::new(prog)
            .arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok()
        {
            return;
        }
    }
}
