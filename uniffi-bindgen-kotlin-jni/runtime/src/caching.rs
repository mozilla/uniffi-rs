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
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::OnceLock;

use jni_sys::*;

use crate::{JniResultExt, JniString};

// Like the cached classes below, this global reference lives for the lifetime of the library.
static CLASS_LOADER: AtomicPtr<_jobject> = AtomicPtr::new(std::ptr::null_mut());

/// Save the defining loader when Kotlin initializes uniffi.Scaffolding.
///
/// # Safety
/// Pass the current thread's JNIEnv and the Scaffolding class.
pub unsafe fn init_class_loader(env: *mut JNIEnv, scaffolding: jclass) -> anyhow::Result<()> {
    static GET_LOADER: CachedMethod = CachedMethod::new(
        c"java/lang/Class",
        c"getClassLoader",
        c"()Ljava/lang/ClassLoader;",
    );
    if !CLASS_LOADER.load(Ordering::Acquire).is_null() {
        return Ok(());
    }
    let loader = GET_LOADER
        .call_object(env, scaffolding, [])
        .to_anyhow_result(env, "Class.getClassLoader")?;
    // The bootstrap loader can be represented by null.
    if !loader.is_null() {
        let global = ((**env).v1_4.NewGlobalRef)(env, loader);
        // A failed allocation leaves an exception for the calling Java thread.
        if !global.is_null() {
            CLASS_LOADER.store(global, Ordering::Release);
        }
    }
    Ok(())
}

unsafe fn find_class(env: *mut JNIEnv, name: &CStr) -> jclass {
    // FindClass on a newly attached Rust thread uses the system loader, which
    // cannot see application classes on Android. Resolve them with the loader
    // that defined the bindings, without first raising a ClassNotFoundException.
    let loader = CLASS_LOADER.load(Ordering::Acquire);
    let class = if loader.is_null() || name.to_bytes().starts_with(b"java/") {
        ((**env).v1_4.FindClass)(env, name.as_ptr())
    } else {
        static FOR_NAME: CachedStaticMethod = CachedStaticMethod::new(
            c"java/lang/Class",
            c"forName",
            c"(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
        );
        let binary_name =
            JniString::new(name.to_string_lossy().replace('/', ".")).into_jstring(env);
        if binary_name.is_null() {
            ((**env).v1_4.ExceptionClear)(env);
            panic!("Failed to allocate class name");
        }
        let result = FOR_NAME.call_object(
            env,
            [
                jvalue { l: binary_name },
                jvalue { z: false },
                jvalue { l: loader },
            ],
        );
        ((**env).v1_4.DeleteLocalRef)(env, binary_name);
        result
            .to_anyhow_result(env, "Class.forName")
            .expect("Class lookup failed")
    };
    if class.is_null() {
        ((**env).v1_4.ExceptionClear)(env);
        panic!("Class not found: {}", name.to_string_lossy());
    }
    class
}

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
                let class = find_class(env, self.class_name);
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
                let class = find_class(env, self.class_name);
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

/// Caches the JNI class and static method ID for a static method call
pub struct CachedStaticMethod {
    once_lock: OnceLock<(jclass, jmethodID)>,
    class_name: &'static CStr,
    method_name: &'static CStr,
    sig: &'static CStr,
}

impl CachedStaticMethod {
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

    /// Get the class and method id
    ///
    /// # Safety
    ///
    /// env must point to a valid JNIEnv
    pub unsafe fn get(&self, env: *mut JNIEnv) -> (jclass, jmethodID) {
        // Safety we're using the JNI API correctly
        unsafe {
            *self.once_lock.get_or_init(|| {
                let class = find_class(env, self.class_name);
                let method_id = ((**env).v1_4.GetStaticMethodID)(
                    env,
                    class,
                    self.method_name.as_ptr(),
                    self.sig.as_ptr(),
                );
                if method_id.is_null() {
                    panic!(
                        "Static method not found: {} {}",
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
                (class, method_id)
            })
        }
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
