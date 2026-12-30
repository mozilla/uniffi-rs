/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! Test that the results of foreign async methods are freed when Rust drops the future

use std::{
    cell::Cell,
    future::Future,
    mem::ManuallyDrop,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc,
    },
    task::{Context, Poll, Waker},
};
use uniffi::{
    foreign_async_call, foreign_future_complete, ForeignFutureResult, Handle, LiftReturn, Lower,
    LowerError, RustCallStatus, RustCallStatusCode,
};

uniffi::setup_scaffolding!();

/// Counts how many times it's dropped
#[derive(Debug, uniffi::Object)]
struct Tracked {
    drop_count: Arc<AtomicU32>,
}

impl Drop for Tracked {
    fn drop(&mut self) {
        self.drop_count.fetch_add(1, Ordering::Relaxed);
    }
}

#[derive(Debug, uniffi::Error)]
enum TrackedError {
    Failed { tracked: Arc<Tracked> },
}

impl std::fmt::Display for TrackedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for TrackedError {}

#[test]
fn test_result_freed_when_future_already_dropped() {
    let drop_count = Arc::new(AtomicU32::new(0));
    let tracked = Arc::new(Tracked {
        drop_count: drop_count.clone(),
    });
    let callback_info = Cell::new(None);
    let mut future = Box::pin(foreign_async_call(
        foreign_future_complete::<Arc<Tracked>, UniFfiTag>,
        |callback, data, _| callback_info.set(Some((callback, data))),
    ));
    let mut context = Context::from_waker(Waker::noop());
    assert!(future.as_mut().poll(&mut context).is_pending());
    let (callback, data) = callback_info.get().unwrap();

    drop(future);
    callback(
        data,
        ForeignFutureResult {
            return_value: <Arc<Tracked> as Lower<UniFfiTag>>::lower(tracked),
            call_status: RustCallStatus::default(),
        },
    );
    assert_eq!(drop_count.load(Ordering::Relaxed), 1);
}

#[test]
fn test_result_freed_when_future_dropped_after_completion() {
    let drop_count = Arc::new(AtomicU32::new(0));
    let tracked = Arc::new(Tracked {
        drop_count: drop_count.clone(),
    });
    let callback_info = Cell::new(None);
    let mut future = Box::pin(foreign_async_call(
        foreign_future_complete::<Arc<Tracked>, UniFfiTag>,
        |callback, data, _| callback_info.set(Some((callback, data))),
    ));
    let mut context = Context::from_waker(Waker::noop());
    assert!(future.as_mut().poll(&mut context).is_pending());
    let (callback, data) = callback_info.get().unwrap();

    callback(
        data,
        ForeignFutureResult {
            return_value: <Arc<Tracked> as Lower<UniFfiTag>>::lower(tracked),
            call_status: RustCallStatus::default(),
        },
    );
    assert_eq!(drop_count.load(Ordering::Relaxed), 0);
    drop(future);
    assert_eq!(drop_count.load(Ordering::Relaxed), 1);
}

#[test]
fn test_result_not_freed_when_future_takes_it() {
    let drop_count = Arc::new(AtomicU32::new(0));
    let tracked = Arc::new(Tracked {
        drop_count: drop_count.clone(),
    });
    let callback_info = Cell::new(None);
    let mut future = Box::pin(foreign_async_call(
        foreign_future_complete::<Arc<Tracked>, UniFfiTag>,
        |callback, data, _| callback_info.set(Some((callback, data))),
    ));
    let mut context = Context::from_waker(Waker::noop());
    assert!(future.as_mut().poll(&mut context).is_pending());
    let (callback, data) = callback_info.get().unwrap();

    callback(
        data,
        ForeignFutureResult {
            return_value: <Arc<Tracked> as Lower<UniFfiTag>>::lower(tracked),
            call_status: RustCallStatus::default(),
        },
    );
    let Poll::Ready(result) = future.as_mut().poll(&mut context) else {
        panic!("the future should be ready");
    };
    drop(future);
    let tracked = <Arc<Tracked> as LiftReturn<UniFfiTag>>::lift_foreign_return(
        result.return_value,
        result.call_status,
    );
    assert_eq!(drop_count.load(Ordering::Relaxed), 0);
    drop(tracked);
    assert_eq!(drop_count.load(Ordering::Relaxed), 1);
}

#[test]
fn test_error_freed_when_future_already_dropped() {
    let drop_count = Arc::new(AtomicU32::new(0));
    let tracked = Arc::new(Tracked {
        drop_count: drop_count.clone(),
    });
    let callback_info = Cell::new(None);
    let mut future = Box::pin(foreign_async_call(
        foreign_future_complete::<Result<Arc<Tracked>, TrackedError>, UniFfiTag>,
        |callback, data, _| callback_info.set(Some((callback, data))),
    ));
    let mut context = Context::from_waker(Waker::noop());
    assert!(future.as_mut().poll(&mut context).is_pending());
    let (callback, data) = callback_info.get().unwrap();

    drop(future);
    callback(
        data,
        ForeignFutureResult {
            return_value: Handle::default(),
            call_status: RustCallStatus {
                code: RustCallStatusCode::Error,
                error_buf: ManuallyDrop::new(<TrackedError as LowerError<UniFfiTag>>::lower_error(
                    TrackedError::Failed { tracked },
                )),
            },
        },
    );
    assert_eq!(drop_count.load(Ordering::Relaxed), 1);
}

#[test]
fn test_unexpected_error_when_future_already_dropped() {
    let callback_info = Cell::new(None);
    let mut future = Box::pin(foreign_async_call(
        foreign_future_complete::<Arc<Tracked>, UniFfiTag>,
        |callback, data, _| callback_info.set(Some((callback, data))),
    ));
    let mut context = Context::from_waker(Waker::noop());
    assert!(future.as_mut().poll(&mut context).is_pending());
    let (callback, data) = callback_info.get().unwrap();

    drop(future);
    // This must not panic, since foreign code calls the callback
    callback(
        data,
        ForeignFutureResult {
            return_value: Handle::default(),
            call_status: RustCallStatus::error("unexpected"),
        },
    );
}
