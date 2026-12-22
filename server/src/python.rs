//! Embedded Python (PyO3), for sources backed by an asyncio Python library.
//!
//! There is one interpreter per process, started on first use: a server that
//! runs no Python-backed feed never initializes it (it still links
//! libpython). A dedicated OS thread runs an asyncio event loop forever.
//! [`PyRuntime::call`] schedules a coroutine on that loop and waits for its
//! result on tokio's blocking pool, so no tokio worker thread ever waits for
//! the interpreter. Arguments and results cross the boundary as JSON strings,
//! which keeps the Python side free of Rust types. A call whose caller goes
//! away (its feed was stopped, the server is shutting down) is cancelled.
//!
//! Python finds its standard library next to the libpython it was linked
//! with. Third-party packages come from the directories in
//! `OVERLORD_PYTHON_PATH`, added with `site.addsitedir` (the server's own
//! variable rather than `PYTHONPATH`: on Windows CPython does not see
//! variables that `.env` sets after the process has started).

use std::{
    ffi::CString,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::Duration,
};

use anyhow::{Context, anyhow, bail};
use pyo3::{prelude::*, types::PyModule};

/// The process-wide interpreter and its asyncio event loop.
pub struct PyRuntime {
    event_loop: Py<PyAny>,
    /// `asyncio.run_coroutine_threadsafe`.
    submit: Py<PyAny>,
}

/// A Python module loaded from source that is built into the binary.
#[derive(Debug, Clone)]
pub struct PyModuleHandle(Arc<Py<PyModule>>);

static RUNTIME: OnceLock<Result<PyRuntime, String>> = OnceLock::new();

/// Where a call is, shared by the thread that waits for its result and the
/// caller, which may go away first (see [`Abandon`]).
#[derive(Default)]
struct Flight(Mutex<FlightState>);

#[derive(Default)]
enum FlightState {
    /// The coroutine is not scheduled yet.
    #[default]
    Waiting,
    /// Scheduled: the `concurrent.futures.Future` its result arrives in.
    Running(Py<PyAny>),
    /// The caller went away: the coroutine is never scheduled, or was cancelled.
    Abandoned,
    Done,
}

impl Flight {
    /// The state. Nothing can panic while it is locked, but the lock is taken
    /// in a `Drop`, which must not.
    fn state(&self) -> MutexGuard<'_, FlightState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_abandoned(&self) -> bool {
        matches!(*self.state(), FlightState::Abandoned)
    }

    /// Records the scheduled coroutine's future. `false` if the caller went
    /// away meanwhile: nobody is left to cancel it but the one asking.
    fn start(&self, future: Py<PyAny>) -> bool {
        let mut state = self.state();
        if matches!(*state, FlightState::Abandoned) {
            return false;
        }
        *state = FlightState::Running(future);
        true
    }
}

/// Cancels a call when its caller drops it before the result is in. Without
/// this the coroutine ran to its end for nobody (for a deleted feed, a request
/// to X that counts against the account's limit), and its thread waited for
/// it: a server told to stop while a call was under way only exited once the
/// call had come back or timed out, since tokio waits for its blocking tasks.
struct Abandon(Arc<Flight>);

impl Drop for Abandon {
    fn drop(&mut self) {
        let state = std::mem::replace(&mut *self.0.state(), FlightState::Abandoned);
        let FlightState::Running(future) = state else {
            return;
        };
        // On a thread of its own: taking the interpreter can mean waiting for
        // the event loop's thread, the caller may be a tokio worker, and a
        // runtime that is shutting down runs no more blocking tasks.
        let spawned = std::thread::Builder::new()
            .name("python-cancel".into())
            .spawn(move || {
                Python::attach(move |py| {
                    // Wakes the thread waiting in `result()` and, through
                    // asyncio, cancels the coroutine on the event loop.
                    let _ = future.bind(py).call_method0("cancel");
                });
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "could not cancel an abandoned Python call");
        }
    }
}

impl PyRuntime {
    /// The runtime, started by the first call; `site_dirs` (directories of
    /// Python packages) are those of that first call. Blocks while Python
    /// starts, so call it from `spawn_blocking`, and never while attached to
    /// the interpreter.
    pub fn global(site_dirs: &[PathBuf]) -> anyhow::Result<&'static Self> {
        RUNTIME
            .get_or_init(|| Self::start(site_dirs).map_err(|err| format!("{err:#}")))
            .as_ref()
            .map_err(|message| anyhow!("{message}"))
    }

    fn start(site_dirs: &[PathBuf]) -> anyhow::Result<Self> {
        // Leaves signal handling alone, so Ctrl+C still reaches tokio.
        Python::initialize();
        let runtime = Python::attach(|py| -> PyResult<Self> {
            let site = py.import("site")?;
            for dir in site_dirs {
                let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.clone());
                site.call_method1("addsitedir", (dir.to_string_lossy().into_owned(),))?;
            }
            let asyncio = py.import("asyncio")?;
            // Windows' default (proactor) loop lacks `add_reader`, which
            // curl_cffi's asyncio client needs.
            let event_loop = if cfg!(windows) {
                asyncio.getattr("SelectorEventLoop")?.call0()?
            } else {
                asyncio.call_method0("new_event_loop")?
            };
            Ok(Self {
                event_loop: event_loop.unbind(),
                submit: asyncio.getattr("run_coroutine_threadsafe")?.unbind(),
            })
        })
        .map_err(describe)
        .context("starting Python")?;

        let event_loop = Python::attach(|py| runtime.event_loop.clone_ref(py));
        std::thread::Builder::new()
            .name("python-asyncio".into())
            .spawn(move || {
                // The loop gives up the interpreter while it waits for I/O.
                let outcome =
                    Python::attach(|py| event_loop.bind(py).call_method0("run_forever").map(drop));
                if let Err(err) = outcome {
                    tracing::error!(error = %describe(err), "the Python event loop stopped");
                }
            })
            .context("starting the Python event loop thread")?;
        Ok(runtime)
    }

    /// Loads `code` as the module `name`; `file_name` shows in tracebacks.
    /// Blocks: call it from `spawn_blocking`.
    pub fn load(&self, name: &str, file_name: &str, code: &str) -> anyhow::Result<PyModuleHandle> {
        let code = CString::new(code).context("Python source contains a NUL byte")?;
        let file_name = CString::new(file_name)?;
        let module = CString::new(name)?;
        Python::attach(|py| {
            PyModule::from_code(py, &code, &file_name, &module)
                .map(|module| PyModuleHandle(Arc::new(module.unbind())))
        })
        .map_err(describe)
        .with_context(|| format!("loading the Python module `{name}`"))
    }

    /// Awaits `module.function(argument)`, an `async def` that takes one
    /// string and returns one, on the Python event loop. Fails with the Python
    /// exception (`Type: message`), or when it takes longer than `timeout`.
    /// The coroutine is cancelled then, and when this future is dropped.
    pub async fn call(
        &'static self,
        module: &PyModuleHandle,
        function: &'static str,
        argument: String,
        timeout: Duration,
    ) -> anyhow::Result<String> {
        let module = module.clone();
        let flight = Arc::new(Flight::default());
        let _abandon = Abandon(flight.clone());
        tokio::task::spawn_blocking(move || {
            self.call_blocking(&module, function, argument, timeout, &flight)
        })
        .await
        .context("the Python call panicked")?
    }

    fn call_blocking(
        &self,
        module: &PyModuleHandle,
        function: &str,
        argument: String,
        timeout: Duration,
        flight: &Flight,
    ) -> anyhow::Result<String> {
        Python::attach(|py| {
            if flight.is_abandoned() {
                bail!("Python call `{function}` was cancelled");
            }
            let future = module
                .0
                .bind(py)
                .getattr(function)
                .and_then(|function| function.call1((argument,)))
                .and_then(|coroutine| {
                    self.submit
                        .bind(py)
                        .call1((coroutine, self.event_loop.bind(py)))
                })
                .map_err(describe)?;
            if !flight.start(future.clone().unbind()) {
                let _ = future.call_method0("cancel");
                bail!("Python call `{function}` was cancelled");
            }
            // Waiting for the result releases the interpreter.
            let outcome = match future.call_method1("result", (timeout.as_secs_f64(),)) {
                Ok(value) => value.extract::<String>().map_err(describe),
                Err(err) => {
                    let done = future
                        .call_method0("done")
                        .and_then(|done| done.extract::<bool>())
                        .unwrap_or(true);
                    if done {
                        Err(describe(err))
                    } else {
                        let _ = future.call_method0("cancel");
                        Err(anyhow!(
                            "Python call `{function}` timed out after {timeout:?}"
                        ))
                    }
                }
            };
            // Drops the future it holds while the interpreter is still taken.
            *flight.state() = FlightState::Done;
            outcome
        })
    }
}

/// A Python exception as `Type: message`.
fn describe(err: PyErr) -> anyhow::Error {
    Python::attach(|py| {
        let kind = err
            .get_type(py)
            .name()
            .map(|name| name.to_string())
            .unwrap_or_else(|_| "Exception".to_owned());
        let message = err
            .value(py)
            .str()
            .map(|message| message.to_string_lossy().into_owned())
            .unwrap_or_default();
        if message.is_empty() {
            anyhow!("{kind}")
        } else {
            anyhow!("{kind}: {message}")
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = r#"
import asyncio
import json

async def echo(argument):
    await asyncio.sleep(0)
    return json.dumps({"got": json.loads(argument), "loop": asyncio.get_running_loop().is_running()})

async def fail(argument):
    raise ValueError("nope: " + argument)

CANCELLED = []

async def slow(argument):
    try:
        await asyncio.sleep(30)
    except asyncio.CancelledError:
        CANCELLED.append(argument)
        raise
    return ""

async def cancelled(argument):
    return json.dumps(CANCELLED)
"#;

    async fn module() -> (&'static PyRuntime, PyModuleHandle) {
        tokio::task::spawn_blocking(|| {
            let runtime = PyRuntime::global(&[]).unwrap();
            let module = runtime
                .load("overlord_python_test", "test.py", CODE)
                .unwrap();
            (runtime, module)
        })
        .await
        .unwrap()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn awaits_a_coroutine_on_the_event_loop() {
        let (runtime, module) = module().await;
        let calls = (0..8).map(|n| {
            let module = module.clone();
            async move {
                let argument = format!(r#"{{"n":{n}}}"#);
                runtime
                    .call(&module, "echo", argument, Duration::from_secs(10))
                    .await
            }
        });
        for (n, reply) in futures::future::join_all(calls)
            .await
            .into_iter()
            .enumerate()
        {
            let reply: serde_json::Value = serde_json::from_str(&reply.unwrap()).unwrap();
            assert_eq!(reply, serde_json::json!({"got": {"n": n}, "loop": true}));
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn reports_exceptions_and_timeouts() {
        let (runtime, module) = module().await;
        let err = runtime
            .call(&module, "fail", "x".into(), Duration::from_secs(10))
            .await
            .unwrap_err();
        assert_eq!(err.to_string(), "ValueError: nope: x");

        let err = runtime
            .call(&module, "slow", String::new(), Duration::from_millis(100))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("timed out"), "{err}");

        let err = runtime
            .call(&module, "missing", String::new(), Duration::from_secs(10))
            .await
            .unwrap_err();
        assert!(err.to_string().starts_with("AttributeError"), "{err}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_dropped_call_is_cancelled() {
        let (runtime, module) = module().await;
        let cancelled = async || -> Vec<String> {
            let reply = runtime
                .call(&module, "cancelled", String::new(), Duration::from_secs(10))
                .await
                .unwrap();
            serde_json::from_str(&reply).unwrap()
        };

        // The caller gives up long before the call's own timeout.
        let call = runtime.call(&module, "slow", "dropped".into(), Duration::from_secs(30));
        assert!(
            tokio::time::timeout(Duration::from_millis(200), call)
                .await
                .is_err()
        );
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while !cancelled().await.contains(&"dropped".to_owned()) {
            assert!(
                tokio::time::Instant::now() < deadline,
                "the coroutine was never cancelled"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        // A timeout cancels the coroutine too.
        let err = runtime
            .call(&module, "slow", "late".into(), Duration::from_millis(100))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("timed out"), "{err}");
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while !cancelled().await.contains(&"late".to_owned()) {
            assert!(tokio::time::Instant::now() < deadline);
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    #[test]
    fn load_reports_syntax_errors() {
        let runtime = PyRuntime::global(&[]).unwrap();
        let err = runtime
            .load("overlord_broken", "broken.py", "def (:")
            .unwrap_err();
        assert!(format!("{err:#}").contains("SyntaxError"), "{err:#}");
    }
}
