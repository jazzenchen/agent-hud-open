//! Windows attaches HUD through Codex's own proxy. Desktop launches explicitly
//! from Settings with a per-launch pipe, never through the login environment.
//! A small headless relay lives with Desktop so quitting HUD leaves its turn alone.
use super::*;
use agent_hud_core::l10n::tr;
use process::{CommandPlan, NativeProcessRunner, ProcessRunner};
use std::{
    io::{self, BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};
use tokio::{net::windows::named_pipe::NamedPipeServer, task::JoinSet};
use uuid::Uuid;

type Outcome<T> = std::result::Result<T, String>;
const TIMEOUT: Duration = Duration::from_secs(5);
const PROGRAM: &str = "AGENTHUD_CODEX_BRIDGE_PROGRAM";

pub(super) fn frames(data: &Path, timeout: Duration) -> Result<Box<dyn process::Frames>> {
    proxy::frames(data, timeout)
}

// The shared observer changes no user settings and never launches Desktop.
pub(super) fn publish(_: &Path) -> Outcome<bool> {
    Ok(false)
}

pub(super) fn withdraw(_: &Path) -> Outcome<()> {
    Ok(())
}

fn program() -> Outcome<PathBuf> {
    StartConfig::find(&crate::os::home_dir()?)
        .codex()
        .filter(|p| p.is_absolute())
        .ok_or_else(|| tr!("Could not find the Codex CLI."))
}

pub(super) fn ready(data: &Path, timeout: Duration) -> Outcome<StdioServer> {
    if let Ok(server) = open(data, timeout) {
        return Ok(server);
    }
    let unavailable = || tr!("Could not connect to the Codex sharing service. Try again.");
    let output = NativeProcessRunner
        .run(&CommandPlan {
            executable: program()?,
            arguments: ["app-server", "daemon", "start"].map(String::from).to_vec(),
            directory: None,
            environment: [("CODEX_HOME".into(), data.to_string_lossy().into_owned())].into(),
            timeout: Duration::from_secs(18),
        })
        .map_err(|_| unavailable())?;
    proxy::check_start(&output)?;
    open(data, timeout).map_err(|_| unavailable())
}

/// Only the local Settings button calls this. Recheck the daemon before
/// handing an address to Desktop, including after a failed startup restore.
pub fn launch_shared_desktop() -> Outcome<()> {
    let enabled = || crate::brand::switched_on(&crate::delivery::CODEX_SHARING);
    let disabled = || tr!("Turn on app-server sharing first.");
    let revision = SHARING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .begin_launch(enabled())
        .ok_or_else(disabled)?;
    let data = crate::clients::codex::data_directory()?;
    prepare(data.clone(), revision)?;
    if active(&data).is_none() {
        return Err(disabled());
    }
    let failed = || tr!("Could not open the private connection to Codex Desktop.");
    let mut cmd = Command::new(std::env::current_exe().map_err(|_| failed())?);
    cmd.arg("--codex-desktop-bridge")
        .env(PROGRAM, program()?)
        .env("CODEX_HOME", &data)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    crate::os::configure_command(&mut cmd);
    let mut child = crate::os::spawn(&mut cmd).map_err(|_| failed())?;
    let stdout = child.stdout.take().expect("piped stdout");
    let (send, receive) = mpsc::sync_channel(2);
    // Only the pipe ID and the upgrade acknowledgement cross this channel.
    let launch = || -> Outcome<()> {
        std::thread::Builder::new()
            .spawn(move || {
                for line in BufReader::new(stdout).lines().take(2).map_while(|l| l.ok()) {
                    if send.send(line).is_err() {
                        break;
                    }
                }
            })
            .map_err(|_| failed())?;
        let id = receive
            .recv_timeout(TIMEOUT)
            .ok()
            .and_then(|text| Uuid::parse_str(&text).ok())
            .ok_or_else(failed)?;
        // Serialize the handoff with switch-off and shutdown, never the
        // wait for the bridge or Desktop's WebSocket handshake.
        let state = SHARING.lock().unwrap_or_else(|e| e.into_inner());
        if !enabled() || !state.can_launch(revision, &data) {
            return Err(disabled());
        }
        crate::os::launch_shared_codex_desktop(&data, &bridge::desktop_url(id))
    };
    if let Err(error) = launch() {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    // Never kill a launched Desktop or detach it from an in-flight turn.
    if receive.recv_timeout(Duration::from_secs(35)).as_deref() != Ok("connected") {
        return Err(tr!(
            "Codex Desktop did not connect. Quit it from the system tray and open it here again."
        ));
    }
    Ok(())
}

/// Runs before Tauri initialization, without installing hooks, starting
/// another HUD, or reading messages. There is no system-wide listener.
pub fn desktop_bridge() -> i32 {
    let Some(program) = std::env::var_os(PROGRAM)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    else {
        return 2;
    };
    let Ok(data) = crate::clients::codex::data_directory() else {
        return 2;
    };
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return 1;
    };
    let result = runtime.block_on(serve(program, data));
    runtime.shutdown_timeout(Duration::from_secs(2));
    i32::from(result.is_err())
}

fn notify_parent(text: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "{text}")?;
    out.flush()
}

async fn serve(program: PathBuf, data: PathBuf) -> Outcome<()> {
    let id = Uuid::new_v4();
    let pipe = bridge::pipe_name(id);
    let mut listener = crate::os::pipe::pipe(&pipe, true)?;
    notify_parent(&id.to_string()).map_err(|e| e.to_string())?;
    let connected = Arc::new(AtomicBool::new(false));
    let mut jobs = JoinSet::new();
    loop {
        // Hold an instance across accepts to keep ownership of the pipe.
        // Allow Desktop to reconnect briefly after an update or restart.
        let grace = if connected.load(Ordering::Acquire) {
            20
        } else {
            40
        };
        tokio::select! {
            _ = jobs.join_next(), if !jobs.is_empty() => {},
            _ = tokio::time::sleep(Duration::from_secs(grace)), if jobs.is_empty() => break,
            incoming = listener.connect(), if jobs.len() < 16 => {
                incoming.map_err(|e| e.to_string())?;
                let next = crate::os::pipe::pipe(&pipe, false)?;
                jobs.spawn(forward(listener, program.clone(), data.clone(), connected.clone()));
                listener = next;
            }
        }
    }
    Ok(())
}

async fn forward(
    pipe: NamedPipeServer,
    program: PathBuf,
    data: PathBuf,
    connected: Arc<AtomicBool>,
) -> Result<()> {
    let mut cmd = crate::os::engine_command(&program, &["app-server", "proxy"])
        .map_err(Failure::Unsupported)?;
    cmd.env_remove(PROGRAM)
        .env("CODEX_HOME", data)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    crate::os::configure_command(&mut cmd);
    let job = process::Job::new()?;
    let mut child = crate::os::spawn(&mut cmd)?;
    if let Err(e) = job.assign(&child) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(e);
    }
    let input = tokio::process::ChildStdin::from_std(child.stdin.take().expect("piped stdin"))?;
    let output = tokio::process::ChildStdout::from_std(child.stdout.take().expect("piped stdout"))?;
    let result = bridge::relay(pipe, input, output, || {
        if !connected.swap(true, Ordering::AcqRel) {
            let _ = notify_parent("connected");
        }
    })
    .await;
    // Only this connection's proxy is in the job, never the shared daemon.
    drop(job);
    result.map_err(Into::into)
}

#[cfg(test)]
#[tokio::test]
async fn private_pipe_accepts_desktop_and_keeps_exclusive_ownership() {
    use tokio::io::{duplex, AsyncReadExt, AsyncWriteExt};
    use tokio::net::windows::named_pipe::ClientOptions;

    let id = Uuid::new_v4();
    let name = bridge::pipe_name(id);
    let listener = crate::os::pipe::pipe(&name, true).unwrap();
    assert!(crate::os::pipe::pipe(&name, true).is_err());
    let url = bridge::desktop_url(id);
    let path = url
        .strip_prefix("ws+unix:")
        .unwrap()
        .strip_suffix(":/rpc")
        .unwrap();
    let mut app = ClientOptions::new().open(path).unwrap();
    let (server, mut daemon) = duplex(512);
    let (output, input) = tokio::io::split(server);
    let connected = AtomicBool::new(false);
    let exchange = async {
        listener.connect().await.unwrap();
        let _next = crate::os::pipe::pipe(&name, false).unwrap();
        let transfer = bridge::relay(listener, input, output, || {
            connected.store(true, Ordering::Release)
        });
        let exercise = async {
            app.write_all(b"GET /rpc HTTP/1.1\r\n\r\n").await.unwrap();
            let mut request = [0; 21];
            daemon.read_exact(&mut request).await.unwrap();
            assert_eq!(&request, b"GET /rpc HTTP/1.1\r\n\r\n");
            assert!(!connected.load(Ordering::Acquire));
            let reply = b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n\x89\x00";
            daemon.write_all(reply).await.unwrap();
            let mut received = vec![0; reply.len()];
            app.read_exact(&mut received).await.unwrap();
            assert_eq!(received, reply);
            assert!(connected.load(Ordering::Acquire));
            daemon.shutdown().await.unwrap();
        };
        tokio::join!(transfer, exercise).0.unwrap();
    };
    tokio::time::timeout(TIMEOUT, exchange).await.unwrap();
}
