/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! This module contains code to handle foreign callbacks - C-ABI functions that are defined by a
//! foreign language, then registered with UniFFI.  These callbacks are used to implement callback
//! interfaces, async scheduling etc. Foreign callbacks are registered at startup, when the foreign
//! code loads the exported library. For each callback type, we also define a "cell" type for
//! storing the callback.

use std::{
    ptr::{null_mut, NonNull},
    sync::atomic::{AtomicPtr, Ordering},
};

/// Cell type that stores a pointer to a `T` owned by foreign code.
#[doc(hidden)]
pub struct UniffiForeignPointerCell<T>(AtomicPtr<T>);

impl<T> UniffiForeignPointerCell<T> {
    pub const fn new() -> Self {
        Self(AtomicPtr::new(null_mut()))
    }

    /// Store a pointer that [Self::get] will return as a `&T`.
    ///
    /// # Safety
    ///
    /// `callback` must point to a valid `T` that is never freed.
    pub unsafe fn set(&self, callback: NonNull<T>)
    where
        T: Sync,
    {
        self.0.store(callback.as_ptr(), Ordering::Release);
    }

    pub fn get(&self) -> &T {
        let ptr = NonNull::new(self.0.load(Ordering::Acquire))
            .expect("Foreign pointer not set.  This is likely a uniffi bug.");
        // SAFETY: `set` requires the pointer is never freed.
        unsafe { ptr.as_ref() }
    }
}

impl<T> Default for UniffiForeignPointerCell<T> {
    fn default() -> Self {
        Self::new()
    }
}

// The cell never owns or drops the `T`, it only hands out `&T`. `set` requires `T: Sync`, so that's
// safe from any thread.
unsafe impl<T> Send for UniffiForeignPointerCell<T> {}
unsafe impl<T> Sync for UniffiForeignPointerCell<T> {}
