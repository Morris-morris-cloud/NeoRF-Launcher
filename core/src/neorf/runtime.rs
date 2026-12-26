use std::sync::OnceLock;

use crate::network::NeoRFHttpClient;
use tokio::runtime::Runtime;

static NEORF_RUNTIME: OnceLock<Runtime> = OnceLock::new();

pub fn neorf_runtime() -> &'static Runtime {
    NEORF_RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .thread_name(crate::brand::NEORF_THREAD_NAME)
            .build()
            .expect("无法创建 tokio runtime")
    })
}

pub fn neorf_block_on<F: std::future::Future>(future: F) -> F::Output {
    neorf_runtime().block_on(future)
}

pub fn neorf_http() -> Result<NeoRFHttpClient, crate::network::NeoRFError> {
    NeoRFHttpClient::new()
}
