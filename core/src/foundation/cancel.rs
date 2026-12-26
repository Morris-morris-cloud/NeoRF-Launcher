use std::sync::Arc;

use tokio::sync::watch;

/// A cooperative cancellation signal shared by a download/install operation.
///
/// Cancellation is asynchronous: once cancelled it stays cancelled, and every
/// receiver is woken up by the watch channel.
#[derive(Debug, Clone)]
pub struct NeoRFCancelToken {
    sender: Arc<watch::Sender<bool>>,
}

impl Default for NeoRFCancelToken {
    fn default() -> Self {
        Self::new()
    }
}

impl NeoRFCancelToken {
    pub fn new() -> Self {
        let (sender, _receiver) = watch::channel(false);
        Self {
            sender: Arc::new(sender),
        }
    }

    pub fn cancel(&self) {
        self.sender.send_replace(true);
    }

    pub fn is_cancelled(&self) -> bool {
        *self.sender.borrow()
    }

    /// Resolves as soon as the token was cancelled. Already-cancelled tokens
    /// resolve immediately.
    pub async fn cancelled(&self) {
        if self.is_cancelled() {
            return;
        }
        let mut receiver = self.sender.subscribe();
        while !*receiver.borrow() {
            if receiver.changed().await.is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn cancellation_wakes_waiters_and_is_sticky() {
        let token = NeoRFCancelToken::new();
        assert!(!token.is_cancelled());
        let waiter = token.clone();
        let task = tokio::spawn(async move { waiter.cancelled().await });
        token.cancel();
        tokio::time::timeout(Duration::from_millis(200), task)
            .await
            .unwrap()
            .unwrap();
        assert!(token.is_cancelled());
        tokio::time::timeout(Duration::from_millis(50), token.cancelled())
            .await
            .unwrap();
    }
}
