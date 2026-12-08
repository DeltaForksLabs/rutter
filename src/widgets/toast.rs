// Copyright (c) DeltaForks Labs
// Licensed under the MIT License OR Apache 2.0.

//! Actionable notifications and asynchronous task tracking.

use std::future::Future;
use std::sync::{
    Arc, Mutex, Weak,
    atomic::{AtomicBool, Ordering},
};
use std::task::{Context, Wake, Waker};
use std::thread;

use crate::widget::{ToastKind, ToastPosition};

/// Button properties for the optional toast action.
#[derive(Debug, Clone)]
pub struct ToastActionProps<'a, Msg> {
    pub label: &'a str,
    pub on_press: Msg,
    pub disabled: bool,
}

impl<'a, Msg> ToastActionProps<'a, Msg> {
    pub fn new(label: &'a str, on_press: Msg) -> Self {
        Self {
            label,
            on_press,
            disabled: false,
        }
    }
}

/// Text and optional decorations for a single notification state.
#[derive(Debug, Clone)]
pub struct ToastContent<'a, Msg> {
    pub title: &'a str,
    pub description: Option<&'a str>,
    /// Decorative SVG bytes; the title and description provide the accessible text.
    pub icon: Option<&'a [u8]>,
    pub action_props: Option<ToastActionProps<'a, Msg>>,
}

impl<'a, Msg> ToastContent<'a, Msg> {
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            description: None,
            icon: None,
            action_props: None,
        }
    }
}

/// Copy used as a task progresses. The same widget ID is used for all phases.
#[derive(Debug, Clone)]
pub struct ToastPromiseContent<'a, Msg> {
    pub loading: ToastContent<'a, Msg>,
    pub success: ToastContent<'a, Msg>,
    pub error: ToastContent<'a, Msg>,
}

#[derive(Debug, Clone, Copy)]
pub struct ToastOptions {
    /// Physical viewport corner, even in RTL layouts.
    pub position: ToastPosition,
    /// Display time in milliseconds (zero is persistent). Loading is always persistent.
    pub duration_ms: u32,
    /// Whether to render a close button. The default is `true`.
    pub dismissible: bool,
}

impl Default for ToastOptions {
    fn default() -> Self {
        Self {
            position: ToastPosition::BottomRight,
            duration_ms: 5_000,
            dismissible: true,
        }
    }
}

/// The current outcome of a tracked task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastPhase {
    Loading,
    Success,
    Error,
}

/// A cloneable observer for a task. Dropping the observer does not cancel the task.
#[derive(Debug, Clone)]
pub struct ToastPromise(Arc<Mutex<PromiseState>>);

#[derive(Debug)]
struct PromiseState {
    phase: ToastPhase,
    listeners: Vec<Weak<ToastWake>>,
}

impl ToastPromise {
    pub fn phase(&self) -> ToastPhase {
        self.0.lock().unwrap().phase
    }

    pub(crate) fn same_task(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub(crate) fn watch(&self, wake: &Arc<ToastWake>, displayed: ToastPhase) {
        let mut state = self.0.lock().unwrap();
        if state.phase == ToastPhase::Loading {
            state.listeners.retain(|weak| weak.strong_count() > 0);
            let listener = Arc::downgrade(wake);
            if !state.listeners.iter().any(|weak| weak.ptr_eq(&listener)) {
                state.listeners.push(listener);
            }
        }
        if state.phase != displayed {
            drop(state);
            wake.notify();
        }
    }

    fn settle(&self, phase: ToastPhase) {
        let listeners = {
            let mut state = self.0.lock().unwrap();
            state.phase = phase;
            std::mem::take(&mut state.listeners)
        };
        for listener in listeners.into_iter().filter_map(|weak| weak.upgrade()) {
            listener.notify();
        }
    }
}

struct PendingTask(Option<ToastPromise>);

impl Drop for PendingTask {
    fn drop(&mut self) {
        if let Some(promise) = self.0.take() {
            promise.settle(ToastPhase::Error);
        }
    }
}

/// Tracks a future driven by the application's executor, preserving its result.
/// Dropping the returned future before completion marks the toast as an error.
pub fn track<F, T, E>(future: F) -> (ToastPromise, impl Future<Output = Result<T, E>>)
where
    F: Future<Output = Result<T, E>>,
{
    let promise = ToastPromise(Arc::new(Mutex::new(PromiseState {
        phase: ToastPhase::Loading,
        listeners: Vec::new(),
    })));
    let mut pending = PendingTask(Some(promise.clone()));
    (promise, async move {
        let result = future.await;
        pending.0.take().unwrap().settle(if result.is_ok() {
            ToastPhase::Success
        } else {
            ToastPhase::Error
        });
        result
    })
}

/// Starts a runtime-independent future on a native worker thread.
/// For futures that require a runtime such as Tokio, use [`track`] instead.
/// A worker creation failure is returned to the caller. This does not cancel
/// the future when the visual toast is dismissed.
pub fn promise<F, T: 'static, E: 'static>(future: F) -> std::io::Result<ToastPromise>
where
    F: Future<Output = Result<T, E>> + Send + 'static,
{
    let (promise, work) = track(future);
    thread::Builder::new()
        .name("rutter-toast".into())
        .spawn(move || {
            let waker = Waker::from(Arc::new(WorkerWake(thread::current())));
            let mut context = Context::from_waker(&waker);
            let mut work = std::pin::pin!(work);
            while work.as_mut().poll(&mut context).is_pending() {
                thread::park();
            }
        })?;
    Ok(promise)
}

struct WorkerWake(thread::Thread);

impl Wake for WorkerWake {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

#[derive(Debug, Default)]
pub(crate) struct ToastWake {
    pending: AtomicBool,
    proxy: Mutex<Option<winit::event_loop::EventLoopProxy>>,
}

impl ToastWake {
    pub(crate) fn set_proxy(&self, proxy: winit::event_loop::EventLoopProxy) {
        *self.proxy.lock().unwrap() = Some(proxy);
    }

    fn notify(&self) {
        if !self.pending.swap(true, Ordering::AcqRel)
            && let Some(proxy) = self.proxy.lock().unwrap().as_ref()
        {
            proxy.wake_up();
        }
    }

    pub(crate) fn take(&self) -> bool {
        self.pending.swap(false, Ordering::AcqRel)
    }
}

/// Data backing a [`crate::Widget::ToastWith`] node. Use the widget constructors
/// to create one without having to construct a task snapshot by hand.
#[derive(Debug, Clone)]
pub struct ToastSpec<'a, Msg> {
    pub(crate) visible: bool,
    pub(crate) content: ToastContent<'a, Msg>,
    pub(crate) kind: ToastKind,
    pub(crate) options: ToastOptions,
    pub(crate) on_dismiss: Option<Msg>,
    pub(crate) task: Option<(ToastPromise, ToastPhase)>,
}

impl<Msg> ToastSpec<'_, Msg> {
    pub(crate) fn duration_ms(&self) -> u32 {
        if matches!(self.task, Some((_, ToastPhase::Loading))) {
            0
        } else {
            self.options.duration_ms
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::{pending, poll_fn, ready};
    use std::task::Poll;
    use std::time::Duration;

    #[test]
    fn toast_track_notifies_early_and_late_listeners_and_reports_drops() {
        let (task, future) = track(ready(Ok::<_, ()>(7)));
        let mut future = std::pin::pin!(future);
        let wake = Arc::new(ToastWake::default());
        task.watch(&wake, ToastPhase::Loading);
        assert!(!wake.take());
        assert_eq!(
            future
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop())),
            Poll::Ready(Ok(7))
        );
        assert!(wake.take());
        assert_eq!(task.phase(), ToastPhase::Success);
        task.watch(&wake, ToastPhase::Loading);
        assert!(wake.take(), "completion before subscription cannot be lost");
        task.watch(&wake, ToastPhase::Success);
        assert!(!wake.take());

        let (task, future) = track(pending::<Result<(), ()>>());
        task.watch(&wake, ToastPhase::Loading);
        drop(future);
        assert!(wake.take());
        assert_eq!(task.phase(), ToastPhase::Error);
    }

    #[test]
    fn toast_promise_worker_repolls_after_a_wake_during_poll() {
        let (sent, received) = std::sync::mpsc::channel();
        let mut first_poll = true;
        let _task = promise(poll_fn(move |context| {
            if std::mem::take(&mut first_poll) {
                context.waker().wake_by_ref();
                Poll::Pending
            } else {
                sent.send(()).unwrap();
                Poll::Ready(Ok::<_, ()>(()))
            }
        }))
        .unwrap();
        received.recv_timeout(Duration::from_secs(5)).unwrap();
    }
}
