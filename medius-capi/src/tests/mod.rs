//! In-crate tests for the C ABI: `helpers` needs no features; `abi` drives the full surface through the mock box, gated on `mock`; `pad` runs the sample messages in `tests/vectors` through it.

mod helpers;

#[cfg(feature = "mock")]
mod abi;
#[cfg(feature = "mock")]
mod pad;

// Takes the states a subscription starts with.
#[cfg(feature = "mock")]
unsafe fn pass_start(dev: *mut crate::MediusDevice, stream: *mut crate::MediusEventStream) {
    let (dev, stream) = unsafe { (&(*dev).inner, &(*stream).inner) };
    dev.query_stats().unwrap(); // replied to after the states
    stream.try_iter().for_each(drop);
}
