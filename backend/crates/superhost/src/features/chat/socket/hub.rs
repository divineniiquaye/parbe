use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::{broadcast, mpsc, watch};
use tokio::task::JoinHandle;
use uuid::Uuid;

use super::listener::{self, ChatEvent};
use super::protocol::CLOSE_RECONNECT;

pub const BROADCAST_CAPACITY: usize = 1024;
pub const IDLE_STOP: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdentityKey {
    Visitor(Uuid),
    Staff(Uuid),
}

pub type SocketId = u64;

struct Registered {
    identity: IdentityKey,
    close: mpsc::UnboundedSender<u16>,
}

struct Inner {
    listener: Option<JoinHandle<()>>,
    stopping: Option<JoinHandle<()>>,
    sockets: HashMap<SocketId, Registered>,
    next_id: SocketId,
}

pub struct ChatHub {
    url: Option<String>,
    idle_stop: Duration,
    events: broadcast::Sender<ChatEvent>,
    listener_ready: watch::Sender<bool>,
    inner: Mutex<Inner>,
}

impl ChatHub {
    #[must_use]
    pub fn new(url: Option<String>, idle_stop: Duration) -> Self {
        Self::with_capacity(url, idle_stop, BROADCAST_CAPACITY)
    }

    #[must_use]
    pub fn with_capacity(url: Option<String>, idle_stop: Duration, capacity: usize) -> Self {
        let (events, _) = broadcast::channel(capacity.max(1));
        let (listener_ready, _) = watch::channel(false);
        Self {
            url,
            idle_stop,
            events,
            listener_ready,
            inner: Mutex::new(Inner {
                listener: None,
                stopping: None,
                sockets: HashMap::new(),
                next_id: 0,
            }),
        }
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<ChatEvent> {
        self.events.subscribe()
    }

    #[must_use]
    pub fn has_room(&self, limit: usize) -> bool {
        self.inner().sockets.len() < limit
    }

    #[must_use]
    pub fn listener_running(&self) -> bool {
        self.inner().listener.is_some()
    }

    #[must_use]
    pub fn socket_count(&self) -> usize {
        self.inner().sockets.len()
    }

    pub async fn register(
        self: &Arc<Self>,
        identity: IdentityKey,
        cap: usize,
    ) -> (SocketId, mpsc::UnboundedReceiver<u16>) {
        let (close_tx, close_rx) = mpsc::unbounded_channel();
        let (id, has_listener) = {
            let mut inner = self.inner();
            if let Some(stopping) = inner.stopping.take() {
                stopping.abort();
            }
            let id = inner.next_id;
            inner.next_id += 1;
            inner.sockets.insert(
                id,
                Registered {
                    identity,
                    close: close_tx,
                },
            );
            if inner.listener.is_none()
                && let Some(url) = self.url.clone()
            {
                self.listener_ready.send_replace(false);
                inner.listener = Some(listener::spawn(
                    url,
                    self.events.clone(),
                    self.listener_ready.clone(),
                ));
            }
            // Oldest is the smallest id; the new socket has the largest, so it is never the victim.
            let mut same: Vec<SocketId> = inner
                .sockets
                .iter()
                .filter(|(_, registered)| registered.identity == identity)
                .map(|(id, _)| *id)
                .collect();
            same.sort_unstable();
            while same.len() > cap {
                let victim = same.remove(0);
                if let Some(registered) = inner.sockets.get(&victim) {
                    let _ = registered.close.send(CLOSE_RECONNECT);
                }
            }
            (id, inner.listener.is_some())
        };

        if has_listener {
            let mut ready = self.listener_ready.subscribe();
            if !*ready.borrow_and_update() {
                let _ =
                    tokio::time::timeout(Duration::from_secs(2), ready.wait_for(|value| *value))
                        .await;
            }
        }
        (id, close_rx)
    }

    pub fn closed(self: &Arc<Self>, id: SocketId) {
        let empty = {
            let mut inner = self.inner();
            inner.sockets.remove(&id);
            inner.sockets.is_empty()
        };
        if empty && self.url.is_some() {
            let weak = Arc::downgrade(self);
            let idle = self.idle_stop;
            let handle = tokio::spawn(async move {
                tokio::time::sleep(idle).await;
                if let Some(hub) = weak.upgrade() {
                    hub.stop_if_idle();
                }
            });
            self.inner().stopping = Some(handle);
        }
    }

    fn stop_if_idle(&self) {
        let mut inner = self.inner();
        if !inner.sockets.is_empty() {
            return;
        }
        if let Some(listener) = inner.listener.take() {
            listener.abort();
            self.listener_ready.send_replace(false);
        }
    }
}

impl Drop for ChatHub {
    fn drop(&mut self) {
        let mut inner = self.inner();
        if let Some(listener) = inner.listener.take() {
            listener.abort();
        }
        if let Some(stopping) = inner.stopping.take() {
            stopping.abort();
        }
    }
}
