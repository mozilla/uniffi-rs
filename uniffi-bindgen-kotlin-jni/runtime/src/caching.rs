/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

//! Cache JNI classes and methods
//!
//! This avoids paying the lookup cost each time we want to call the method
//! or check an object's class.
//!
//! This module also contains a bunch of boilerplate for making calls to cached methods.

use std::ffi::CStr;
use std::sync::OnceLock;

use jni_sys::*;

/// Caches a JNI class
pub struct CachedClass {
    once_lock: OnceLock<jobject>,
    class_name: &'static CStr,
}

impl CachedClass {
    pub const fn new(class_name: &'static CStr) -> Self {
        Self {
            once_lock: OnceLock::new(),
            class_name,
        }
    }

    /// Get the class object
    ///
    /// # Safety
    ///
    /// env must point to a valid JNIEnv
    pub unsafe fn get(&self, env: *mut JNIEnv) -> jclass {
        // Safety we're using the JNI API correctly
        unsafe {
            *self.once_lock.get_or_init(|| {
                let class = ((**env).v1_4.FindClass)(env, self.class_name.as_ptr());
                if class.is_null() {
                    panic!("Class not found: {}", self.class_name.to_string_lossy());
                }
                ((**env).v1_4.NewGlobalRef)(env, class)
            })
        }
    }
}

/// Caches a JNI class and method ID for a method call
pub struct CachedMethod {
    once_lock: OnceLock<jmethodID>,
    class_name: &'static CStr,
    method_name: &'static CStr,
    sig: &'static CStr,
}

impl CachedMethod {
    pub const fn new(
        class_name: &'static CStr,
        method_name: &'static CStr,
        sig: &'static CStr,
    ) -> Self {
        Self {
            once_lock: OnceLock::new(),
            class_name,
            method_name,
            sig,
        }
    }

    /// Get the method id
    ///
    /// # Safety
    ///
    /// env must point to a valid JNIEnv
    pub unsafe fn get(&self, env: *mut JNIEnv) -> jmethodID {
        // Safety we're using the JNI API correctly
        unsafe {
            *self.once_lock.get_or_init(|| {
                let class = ((**env).v1_4.FindClass)(env, self.class_name.as_ptr());
                if class.is_null() {
                    panic!("Class not found: {}", self.class_name.to_string_lossy());
                }
                let method_id = ((**env).v1_4.GetMethodID)(
                    env,
                    class,
                    self.method_name.as_ptr(),
                    self.sig.as_ptr(),
                );
                if method_id.is_null() {
                    panic!(
                        "Method not found: {} {}",
                        self.class_name.to_string_lossy(),
                        self.method_name.to_string_lossy(),
                    );
                }
                let class = ((**env).v1_4.NewGlobalRef)(env, class);
                if class.is_null() {
                    panic!(
                        "Failed to create global ref: {} {}",
                        self.class_name.to_string_lossy(),
                        self.method_name.to_string_lossy(),
                    );
                }
                method_id
            })
        }
    }

    /// Call a method that returns void
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return void and the args must match the signature
    pub unsafe fn call_void<const N: usize>(
        &self,
        env: *mut JNIEnv,
        obj: jobject,
        args: [jvalue; N],
    ) -> Result<(), jthrowable> {
        let method_id = self.get(env);
        ((**env).v1_4.CallVoidMethodA)(env, obj, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(())
        } else {
            Err(exc)
        }
    }

    /// Call a method that returns an object
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return an object and the args must match the signature
    pub unsafe fn call_object<const N: usize>(
        &self,
        env: *mut JNIEnv,
        obj: jobject,
        args: [jvalue; N],
    ) -> Result<jobject, jthrowable> {
        let method_id = self.get(env);
        let v = ((**env).v1_4.CallObjectMethodA)(env, obj, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a method that returns a Boolean
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return a Boolean and the args must match the signature
    pub unsafe fn call_boolean<const N: usize>(
        &self,
        env: *mut JNIEnv,
        obj: jobject,
        args: [jvalue; N],
    ) -> Result<jboolean, jthrowable> {
        let method_id = self.get(env);
        let v = ((**env).v1_4.CallBooleanMethodA)(env, obj, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a method that returns a Byte
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return a Byte and the args must match the signature
    pub unsafe fn call_byte<const N: usize>(
        &self,
        env: *mut JNIEnv,
        obj: jobject,
        args: [jvalue; N],
    ) -> Result<jbyte, jthrowable> {
        let method_id = self.get(env);
        let v = ((**env).v1_4.CallByteMethodA)(env, obj, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a method that returns a Short
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return a Short and the args must match the signature
    pub unsafe fn call_short<const N: usize>(
        &self,
        env: *mut JNIEnv,
        obj: jobject,
        args: [jvalue; N],
    ) -> Result<jshort, jthrowable> {
        let method_id = self.get(env);
        let v = ((**env).v1_4.CallShortMethodA)(env, obj, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a method that returns an Int
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return an Int and the args must match the signature
    pub unsafe fn call_int<const N: usize>(
        &self,
        env: *mut JNIEnv,
        obj: jobject,
        args: [jvalue; N],
    ) -> Result<jint, jthrowable> {
        let method_id = self.get(env);
        let v = ((**env).v1_4.CallIntMethodA)(env, obj, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a method that returns a Long
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return a Long and the args must match the signature
    pub unsafe fn call_long<const N: usize>(
        &self,
        env: *mut JNIEnv,
        obj: jobject,
        args: [jvalue; N],
    ) -> Result<jlong, jthrowable> {
        let method_id = self.get(env);
        let v = ((**env).v1_4.CallLongMethodA)(env, obj, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a method that returns a Float
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return a Float and the args must match the signature
    pub unsafe fn call_float<const N: usize>(
        &self,
        env: *mut JNIEnv,
        obj: jobject,
        args: [jvalue; N],
    ) -> Result<jfloat, jthrowable> {
        let method_id = self.get(env);
        let v = ((**env).v1_4.CallFloatMethodA)(env, obj, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a method that returns a Double
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return a Double and the args must match the signature
    pub unsafe fn call_double<const N: usize>(
        &self,
        env: *mut JNIEnv,
        obj: jobject,
        args: [jvalue; N],
    ) -> Result<jdouble, jthrowable> {
        let method_id = self.get(env);
        let v = ((**env).v1_4.CallDoubleMethodA)(env, obj, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }
}

/// A global reference to a generated Kotlin file class, valid for the library lifetime.
/// Rust-created threads cannot rely on FindClass to see application classes.
#[derive(Default)]
pub struct ScaffoldingClass(OnceLock<jclass>);

// Safety: only the jclass global reference is stored, and JNI allows its use on any attached thread.
unsafe impl Sync for ScaffoldingClass {}

impl ScaffoldingClass {
    pub const fn new() -> Self {
        Self(OnceLock::new())
    }

    /// # Safety
    /// Pass the current thread's JNIEnv and the declaring class of the native initializer.
    pub unsafe fn initialize(&'static self, env: *mut JNIEnv, class: jclass) -> anyhow::Result<()> {
        let global = ((**env).v1_4.NewGlobalRef)(env, class);
        if global.is_null() {
            // Let the calling thread handle a pending exception, such as OutOfMemoryError.
            if ((**env).v1_4.ExceptionCheck)(env) {
                return Ok(());
            }
            anyhow::bail!("Failed to retain Scaffolding class");
        }
        if self.0.set(global).is_err() {
            ((**env).v1_4.DeleteGlobalRef)(env, global);
            anyhow::bail!("Scaffolding already initialized");
        }
        Ok(())
    }
}

/// Caches a static method ID on a generated Kotlin file class.
pub struct CachedStaticMethod {
    once_lock: OnceLock<jmethodID>,
    class: &'static ScaffoldingClass,
    method_name: &'static CStr,
    sig: &'static CStr,
}

impl CachedStaticMethod {
    pub const fn new(
        class: &'static ScaffoldingClass,
        method_name: &'static CStr,
        sig: &'static CStr,
    ) -> Self {
        Self {
            once_lock: OnceLock::new(),
            class,
            method_name,
            sig,
        }
    }

    /// # Safety
    /// env must point to a valid JNIEnv
    pub unsafe fn get(&self, env: *mut JNIEnv) -> (jclass, jmethodID) {
        let class = *self.class.0.get().expect("Scaffolding not initialized");
        let method_id = self.once_lock.get_or_init(|| {
            let id = ((**env).v1_4.GetStaticMethodID)(
                env,
                class,
                self.method_name.as_ptr(),
                self.sig.as_ptr(),
            );
            assert!(
                !id.is_null(),
                "Static method not found: {:?} {:?}",
                self.method_name,
                self.sig
            );
            id
        });
        (class, *method_id)
    }

    /// Call a static method that returns void
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return void and the args must match the signature
    pub unsafe fn call_void<const N: usize>(
        &self,
        env: *mut JNIEnv,
        args: [jvalue; N],
    ) -> Result<(), jthrowable> {
        let (class, method_id) = self.get(env);
        ((**env).v1_4.CallStaticVoidMethodA)(env, class, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(())
        } else {
            Err(exc)
        }
    }

    /// Call a static method that returns an object
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return an object and the args must match the signature
    pub unsafe fn call_object<const N: usize>(
        &self,
        env: *mut JNIEnv,
        args: [jvalue; N],
    ) -> Result<jobject, jthrowable> {
        let (class, method_id) = self.get(env);
        let v = ((**env).v1_4.CallStaticObjectMethodA)(env, class, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a static method that returns a boolean
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return a boolean and the args must match the signature
    pub unsafe fn call_boolean<const N: usize>(
        &self,
        env: *mut JNIEnv,
        args: [jvalue; N],
    ) -> Result<jboolean, jthrowable> {
        let (class, method_id) = self.get(env);
        let v = ((**env).v1_4.CallStaticBooleanMethodA)(env, class, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a static method that returns a Byte
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return a Byte and the args must match the signature
    pub unsafe fn call_byte<const N: usize>(
        &self,
        env: *mut JNIEnv,
        args: [jvalue; N],
    ) -> Result<jbyte, jthrowable> {
        let (class, method_id) = self.get(env);
        let v = ((**env).v1_4.CallStaticByteMethodA)(env, class, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a static method that returns a Short
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return a Short and the args must match the signature
    pub unsafe fn call_short<const N: usize>(
        &self,
        env: *mut JNIEnv,
        args: [jvalue; N],
    ) -> Result<jshort, jthrowable> {
        let (class, method_id) = self.get(env);
        let v = ((**env).v1_4.CallStaticShortMethodA)(env, class, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a static method that returns an Int
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return an Int and the args must match the signature
    pub unsafe fn call_int<const N: usize>(
        &self,
        env: *mut JNIEnv,
        args: [jvalue; N],
    ) -> Result<jint, jthrowable> {
        let (class, method_id) = self.get(env);
        let v = ((**env).v1_4.CallStaticIntMethodA)(env, class, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a static method that returns a Long
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return a Long and the args must match the signature
    pub unsafe fn call_long<const N: usize>(
        &self,
        env: *mut JNIEnv,
        args: [jvalue; N],
    ) -> Result<jlong, jthrowable> {
        let (class, method_id) = self.get(env);
        let v = ((**env).v1_4.CallStaticLongMethodA)(env, class, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a static method that returns a Float
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return a Float and the args must match the signature
    pub unsafe fn call_float<const N: usize>(
        &self,
        env: *mut JNIEnv,
        args: [jvalue; N],
    ) -> Result<jfloat, jthrowable> {
        let (class, method_id) = self.get(env);
        let v = ((**env).v1_4.CallStaticFloatMethodA)(env, class, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }

    /// Call a static method that returns a Double
    ///
    /// # Safety
    ///
    /// * env must point to a valid JNIEnv
    /// * The method must return a Double and the args must match the signature
    pub unsafe fn call_double<const N: usize>(
        &self,
        env: *mut JNIEnv,
        args: [jvalue; N],
    ) -> Result<jdouble, jthrowable> {
        let (class, method_id) = self.get(env);
        let v = ((**env).v1_4.CallStaticDoubleMethodA)(env, class, method_id, args.as_ptr());
        let exc = ((**env).v1_4.ExceptionOccurred)(env);
        if exc.is_null() {
            Ok(v)
        } else {
            Err(exc)
        }
    }
}

/// Safety: we can share these between threads since we store global references
unsafe impl std::marker::Sync for CachedClass {}

/// Safety: we can share these between threads since we store global references
unsafe impl std::marker::Sync for CachedMethod {}

/// Safety: we can share these between threads since we store global references
unsafe impl std::marker::Sync for CachedStaticMethod {}
