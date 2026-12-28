// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! The engine as a library for the Android app. The app and the engine talk in the same JSON lines as on Windows,
//! through `app.tunray.android.engine.Native`, and the app hands over the VPN interface and the network it sees.
#![cfg(target_os = "android")]

use std::path::PathBuf;
use std::sync::{Arc, OnceLock, mpsc};

use jni::objects::{JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jint};
use jni::{Env, EnvUnowned, jni_sig, jni_str};
use vpn_core::android::{self, TunFd};
use vpn_core::xray::core::CoreStore;
use vpnd::{Client, Daemon};

struct Engine {
    runtime: tokio::runtime::Runtime,
    daemon: Arc<Daemon>,
    client: Client,
}

static ENGINE: OnceLock<Engine> = OnceLock::new();

/// Runs `f`, turning an error or a panic into a Java exception.
fn call<'l, T: Default>(mut env: EnvUnowned<'l>, f: impl FnOnce(&mut Env<'l>) -> Result<T, jni::errors::Error>) -> T {
    env.with_env(f).resolve::<jni::errors::ThrowRuntimeExAndDefault>()
}

fn start_engine(data: PathBuf, libs: PathBuf, exports: PathBuf, out: mpsc::Sender<String>) -> anyhow::Result<Engine> {
    std::fs::create_dir_all(&data)?;
    std::fs::create_dir_all(&exports)?;
    android::set_exports(exports);
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("tunray").enable_all().build()?;
    let _inside = runtime.enter();
    vpn_core::decoy::start();
    let daemon = Daemon::new(data, CoreStore::new(libs));
    daemon.start_background();
    let client = Client::new(daemon.clone(), move |line| out.send(line).is_ok());
    drop(_inside);
    Ok(Engine { runtime, daemon, client })
}

/// Starts the engine once per process. `sink.onLine(String)` gets every reply and event, always from one thread.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_tunray_android_engine_Native_start<'l>(env: EnvUnowned<'l>, _class: JClass<'l>, data: JString<'l>, libs: JString<'l>, exports: JString<'l>, sink: JObject<'l>) {
    call(env, |env| {
        if ENGINE.get().is_some() {
            return Ok(());
        }
        let (out, lines) = mpsc::channel::<String>();
        let dirs = [data.to_string(), libs.to_string(), exports.to_string()].map(PathBuf::from);
        let sink = env.new_global_ref(sink)?;
        let vm = env.get_java_vm()?;
        std::thread::Builder::new()
            .name("tunray-events".into())
            .spawn(move || {
                let _ = vm.attach_current_thread(|env| -> Result<(), jni::errors::Error> {
                    for line in lines {
                        // A frame per line, so the thread doesn't collect Java strings for as long as the app runs.
                        env.with_local_frame(4, |env| -> Result<(), jni::errors::Error> {
                            let line = env.new_string(&line)?;
                            let sent = env.call_method(&sink, jni_str!("onLine"), jni_sig!("(Ljava/lang/String;)V"), &[JValue::Object(&line)]);
                            if sent.is_err() {
                                env.exception_clear();
                            }
                            Ok(())
                        })?;
                    }
                    Ok(())
                });
            })
            .map_err(|_| jni::errors::Error::JniCall(jni::errors::JniError::Unknown))?;
        let [data, libs, exports] = dirs;
        match start_engine(data, libs, exports, out) {
            Ok(engine) => {
                let _ = ENGINE.set(engine);
            }
            Err(e) => {
                let _ = env.throw_new(jni_str!("java/lang/IllegalStateException"), jni::strings::JNIString::from(format!("{e:#}")));
            }
        }
        Ok(())
    })
}

/// One request, as `{"id": n, "req": {...}}`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_tunray_android_engine_Native_send<'l>(env: EnvUnowned<'l>, _class: JClass<'l>, line: JString<'l>) {
    call(env, |_| {
        if let Some(e) = ENGINE.get() {
            let _inside = e.runtime.enter();
            e.client.line(&line.to_string());
        }
        Ok(())
    })
}

/// The interface VpnService opened, or a negative number once it's closed. The app keeps owning the descriptor.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_tunray_android_engine_Native_setTun<'l>(_env: EnvUnowned<'l>, _class: JClass<'l>, fd: jint, mtu: jint, ipv6: jboolean) {
    android::set_tun((fd >= 0).then_some(TunFd { fd, mtu: mtu as u16, ipv6 }));
}

/// Moves the live connection to the interface set last.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_tunray_android_engine_Native_reopen<'l>(_env: EnvUnowned<'l>, _class: JClass<'l>) {
    if let Some(e) = ENGINE.get() {
        let daemon = e.daemon.clone();
        e.runtime.spawn(async move {
            if let Err(e) = daemon.reopen().await {
                tracing::warn!("couldn't reopen the connection: {e:#}");
            }
        });
    }
}

/// The default network as JSON, or an empty string without one.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_tunray_android_engine_Native_setNetwork<'l>(env: EnvUnowned<'l>, _class: JClass<'l>, json: JString<'l>) {
    call(env, |_| {
        android::set_network(serde_json::from_str(&json.to_string()).ok());
        Ok(())
    })
}
