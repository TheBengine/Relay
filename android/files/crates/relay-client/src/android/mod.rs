//! The way between Relay's core and the Android app (`android/app`). The app
//! owns the window, the notifications and the phone's key store; everything
//! that decides something is here, as on the other systems.
//!
//! The app calls the functions at the end, the core asks the app through
//! `phone::ask`. Nothing here listens on a port.

pub(crate) mod notify;

use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jbyteArray};
use jni::{JNIEnv, JavaVM};
use serde_json::Value;
use std::sync::OnceLock;
use zeroize::Zeroizing;

struct App {
    vm: JavaVM,
    class: GlobalRef,
}

impl App {
    /// `Core.asked(what, with)` in the app. It may wait for the person.
    fn ask(&self, what: &str, with: &Value) -> Option<Value> {
        // Threads stay attached until they end: the call threads ask often.
        let mut env = self.vm.attach_current_thread_permanently().ok()?;
        env.with_local_frame(8, |env| -> jni::errors::Result<Option<Value>> {
            let what = env.new_string(what)?;
            let with = env.new_string(with.to_string())?;
            let class: &JClass = self.class.as_obj().into();
            let answer = env.call_static_method(
                class,
                "asked",
                "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(&what), JValue::Object(&with)],
            );
            if env.exception_check()? {
                env.exception_describe()?;
                env.exception_clear()?;
                return Ok(None);
            }
            let answer = answer?.l()?;
            if answer.is_null() {
                return Ok(None);
            }
            let text: String = env.get_string(&JString::from(answer))?.into();
            Ok(serde_json::from_str(&text).ok())
        })
        .unwrap_or_else(|error| {
            log_line!("android", "the app was not asked: {error}");
            None
        })
    }
}

/// Tells the app something and waits only until it has heard it.
pub(crate) fn tell(what: &str, with: Value) -> bool {
    phone::ask(what, with).is_some()
}

/// Opens an address in the app the person has for it.
pub(crate) fn open(address: &str) -> Result<(), String> {
    tell("open", address.into()).then_some(()).ok_or_else(|| "The phone could not open this address.".into())
}

/// The key everything secret is locked with. The app takes it out of the
/// phone's key store at each start.
pub(crate) static MASTER_KEY: OnceLock<Zeroizing<[u8; 32]>> = OnceLock::new();

fn text(env: &mut JNIEnv, value: &JString) -> String {
    env.get_string(value).map(Into::into).unwrap_or_default()
}

/// Nothing may unwind into Java.
fn guarded<T>(fallback: T, work: impl FnOnce() -> T) -> T {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or(fallback)
}

/// Starts the core once in the life of the process. `settings` is JSON:
/// `files`, `cache`, `libraries` and `web` are folders of the app.
#[no_mangle]
extern "system" fn Java_io_github_thebengine_relay_Core_start<'a>(
    mut env: JNIEnv<'a>,
    class: JClass<'a>,
    context: JObject<'a>,
    settings: JString<'a>,
    key: JByteArray<'a>,
    invitation: JString<'a>,
) -> jboolean {
    guarded(0, || {
        let settings: Value = serde_json::from_str(&text(&mut env, &settings)).unwrap_or_default();
        let invitation = Some(&invitation).filter(|link| !link.is_null()).map(|link| text(&mut env, link));
        let key = env.convert_byte_array(&key).map(Zeroizing::new).ok();
        let Some(key) = key.and_then(|key| <[u8; 32]>::try_from(key.as_slice()).ok()) else {
            return 0;
        };
        if MASTER_KEY.set(Zeroizing::new(key)).is_err() {
            return 1;
        }
        let (Ok(vm), Ok(class), Ok(context)) = (env.get_java_vm(), env.new_global_ref(class), env.new_global_ref(context)) else {
            return 0;
        };
        // SAFETY: the machine and the context live as long as the process;
        // sound (cpal) and WebRTC take them from here.
        unsafe {
            ndk_context::initialize_android_context(
                vm.get_java_vm_pointer().cast(),
                context.as_obj().as_raw().cast(),
            );
            #[cfg(feature = "native-rtc")]
            webrtc_sys::android::ffi::init_android_context(
                vm.get_java_vm_pointer().cast(),
                context.as_obj().as_raw() as usize,
            );
        }
        std::mem::forget(context);
        let app = App { vm, class };
        phone::connect(move |what, with| app.ask(what, with));
        let folder = |name: &str| settings[name].as_str().unwrap_or_default().to_owned();
        let files = folder("files");
        // The same variables as on Linux decide where everything lies. No
        // other thread of the core runs yet.
        std::env::set_var("HOME", &files);
        std::env::set_var("XDG_CONFIG_HOME", format!("{files}/config"));
        std::env::set_var("XDG_DATA_HOME", format!("{files}/data"));
        std::env::set_var("XDG_CACHE_HOME", folder("cache"));
        std::env::set_var("TMPDIR", folder("cache"));
        std::env::set_var("RELAY_ANDROID_LIBRARIES", folder("libraries"));
        std::env::set_var("RELAY_WEB_CLIENT", folder("web"));
        // The certificates the phone trusts; newer phones update them there.
        let trusted = ["/apex/com.android.conscrypt/cacerts", "/system/etc/security/cacerts"]
            .into_iter()
            .find(|path| std::path::Path::new(path).is_dir());
        if let Some(trusted) = trusted {
            std::env::set_var("SSL_CERT_DIR", trusted);
        }
        std::thread::Builder::new()
            .name("relay-core".into())
            .stack_size(8 << 20)
            .spawn(move || run(invitation))
            .is_ok()
            .into()
    })
}

fn run(invitation: Option<String>) {
    crate::tls_crypto::initialize();
    if let Some(folder) = crate::client_log::folder_for(&[]) {
        crate::client_log::open(&folder);
    }
    let previous = crate::client_log::begin_run();
    log_line!("start", "Relay {} starts on Android", env!("CARGO_PKG_VERSION"));
    relay_updater::initialize_tls_provider();
    let launch = crate::invitation_launch::Launch {
        initial: invitation.and_then(|link| crate::invitation::Invitation::parse(&link).ok()),
        ..Default::default()
    };
    let code = crate::web_shell::run(launch, previous);
    log_line!("start", "Relay's core ended with {code}");
    tell("ended", code.into());
}

/// A request of the page. The answer is one block: status, then the type and
/// the caching rule each with their length, then the body.
#[no_mangle]
extern "system" fn Java_io_github_thebengine_relay_Core_request<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    method: JString<'a>,
    path: JString<'a>,
    body: JByteArray<'a>,
) -> jbyteArray {
    let (method, path) = (text(&mut env, &method), text(&mut env, &path));
    let body = if body.is_null() { Vec::new() } else { env.convert_byte_array(&body).unwrap_or_default() };
    let answer = guarded(None, || crate::web_shell::window::request(method, path, body));
    let Some(answer) = answer else {
        return std::ptr::null_mut();
    };
    let mut block = Zeroizing::new(Vec::with_capacity(answer.body.len() + 128));
    block.extend(answer.status.to_be_bytes());
    for part in [&answer.content_type, answer.cache] {
        block.extend((part.len() as u16).to_be_bytes());
        block.extend(part.as_bytes());
    }
    block.extend_from_slice(&answer.body);
    env.byte_array_from_slice(&block).map_or(std::ptr::null_mut(), |array| array.into_raw())
}

/// A message the page posted on its host channel.
#[no_mangle]
extern "system" fn Java_io_github_thebengine_relay_Core_page<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, message: JString<'a>) {
    let message = text(&mut env, &message);
    guarded((), || crate::web_shell::window::heard(&message));
}

/// Something happened in the app: an invitation was opened, the app came to
/// the front, a notification was tapped.
#[no_mangle]
extern "system" fn Java_io_github_thebengine_relay_Core_happened<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    what: JString<'a>,
    with: JString<'a>,
) {
    let (what, with) = (text(&mut env, &what), text(&mut env, &with));
    guarded((), || {
        let with: Value = serde_json::from_str(&with).unwrap_or_default();
        match what.as_str() {
            "notification" => {
                if let Some(id) = with.as_u64() {
                    notify::clicked(id);
                }
            }
            _ => crate::web_shell::window::happened(&what, &with),
        }
    });
}
