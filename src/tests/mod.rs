mod async_query;
mod behavior;
mod catch;
mod clip;
mod close;
mod concurrency;
mod device_info;
mod discover;
mod keepalive;
mod keyboard;
mod led;
mod lock;
mod movement;
mod options;
mod pad;
mod patch;
#[cfg(target_os = "linux")]
mod port_busy;
mod rewrite;
mod robustness;
mod transfer;
mod transform;
mod update;

mod correlation;
mod reconcile;
mod reconnect;
mod restart;

// A stream past the states its subscription starts with.
#[cfg(feature = "mock")]
fn started(
    dev: &crate::Device,
    filters: impl IntoIterator<Item = crate::CatchFilter>,
) -> crate::EventStream {
    let stream = dev.catch_events(filters).unwrap();
    dev.query_stats().unwrap(); // replied to after the states
    stream.try_iter().for_each(drop);
    stream
}
