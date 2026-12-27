//! Checks the account password with PAM before a new keyring takes it,
//! so the keyring and the account share one password and typing it at the
//! lock screen can unlock both. The service is Denial's lock screen's:
//! `DENIAL_PAM_SERVICE`, else `login`. libpam is loaded when first
//! needed, as Denial's compositor loads it, so the agent links nothing new.
//! A user checking their own password goes through pam_unix's setuid
//! helper; nothing here needs privileges.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;

use zeroize::Zeroizing;

const PAM_SUCCESS: c_int = 0;
const PAM_BUF_ERR: c_int = 5;
const PAM_CONV_ERR: c_int = 19;
const PAM_PROMPT_ECHO_OFF: c_int = 1;
const PAM_PROMPT_ECHO_ON: c_int = 2;
const PAM_SILENT: c_int = 0x8000;

#[repr(C)]
struct Message {
    style: c_int,
    text: *const c_char,
}

#[repr(C)]
struct Response {
    text: *mut c_char,
    code: c_int,
}

#[repr(C)]
struct Conversation {
    talk: extern "C" fn(c_int, *mut *const Message, *mut *mut Response, *mut c_void) -> c_int,
    data: *mut c_void,
}

type Start = unsafe extern "C" fn(
    *const c_char,
    *const c_char,
    *const Conversation,
    *mut *mut c_void,
) -> c_int;
type Authenticate = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type End = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;

/// The PAM service: Denial's lock screen's.
fn service() -> String {
    std::env::var("DENIAL_PAM_SERVICE")
        .ok()
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 64
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
        .unwrap_or_else(|| "login".into())
}

/// Answers every hidden prompt with the password, every shown one with
/// the user's name; the password is the conversation's data.
extern "C" fn talk(
    count: c_int,
    messages: *mut *const Message,
    responses: *mut *mut Response,
    data: *mut c_void,
) -> c_int {
    if count <= 0 || count > 32 || messages.is_null() || responses.is_null() {
        return PAM_CONV_ERR;
    }
    let count = count as usize;
    // SAFETY: calloc of `count` responses; PAM frees them and each answer.
    let replies = unsafe { libc::calloc(count, std::mem::size_of::<Response>()) } as *mut Response;
    if replies.is_null() {
        return PAM_BUF_ERR;
    }
    // SAFETY: data is the `Answers` `check` passes and keeps alive for pam_authenticate.
    let answers = unsafe { &*(data as *const Answers) };
    for index in 0..count {
        // SAFETY: Linux-PAM passes an array of `count` message pointers.
        let message = unsafe { &**messages.add(index) };
        let answer = match message.style {
            PAM_PROMPT_ECHO_OFF => Some(answers.password.as_ptr().cast::<c_char>()),
            PAM_PROMPT_ECHO_ON => Some(answers.user.as_ptr()),
            _ => None,
        };
        if let Some(answer) = answer {
            // SAFETY: strdup of a NUL-terminated string PAM will free.
            let copy = unsafe { libc::strdup(answer) };
            // SAFETY: index < count, inside the calloc'd array.
            unsafe { (*replies.add(index)).text = copy };
        }
    }
    // SAFETY: responses is PAM's out pointer.
    unsafe { *responses = replies };
    PAM_SUCCESS
}

struct Answers {
    user: CString,
    password: Zeroizing<Vec<u8>>,
}

/// Whether `password` is `user`'s account password. An error (no libpam,
/// a missing symbol) counts as no: a keyring never takes an unchecked
/// password as the account's.
pub fn check(user: &str, password: &str) -> bool {
    match run(user, password) {
        Ok(ok) => ok,
        Err(error) => {
            eprintln!("denial-polkit-agent: could not check the account password: {error}");
            false
        }
    }
}

fn run(user: &str, password: &str) -> Result<bool, String> {
    if password.as_bytes().contains(&0) {
        return Ok(false);
    }
    let mut bytes = Zeroizing::new(password.as_bytes().to_vec());
    bytes.push(0);
    let answers = Answers {
        user: CString::new(user).map_err(|_| "a user name with NUL")?,
        password: bytes,
    };
    let service = CString::new(service()).expect("checked for NUL");
    // SAFETY: dlopen with a constant name; the handle is never closed, as
    // modules PAM loads may stay referenced.
    let library =
        unsafe { libc::dlopen(c"libpam.so.0".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if library.is_null() {
        return Err("libpam.so.0 is not installed".into());
    }
    let symbol = |name: &CStr| {
        // SAFETY: library is a live handle; name is NUL-terminated.
        let found = unsafe { libc::dlsym(library, name.as_ptr()) };
        (!found.is_null())
            .then_some(found)
            .ok_or_else(|| format!("libpam lacks {}", name.to_string_lossy()))
    };
    // SAFETY: Linux-PAM's documented signatures for these three symbols.
    let (start, authenticate, end) = unsafe {
        (
            std::mem::transmute::<*mut c_void, Start>(symbol(c"pam_start")?),
            std::mem::transmute::<*mut c_void, Authenticate>(symbol(c"pam_authenticate")?),
            std::mem::transmute::<*mut c_void, End>(symbol(c"pam_end")?),
        )
    };
    let conversation = Conversation {
        talk,
        data: &answers as *const Answers as *mut c_void,
    };
    let mut handle = ptr::null_mut();
    // SAFETY: every pointer stays alive until pam_end below.
    let started = unsafe {
        start(
            service.as_ptr(),
            answers.user.as_ptr(),
            &conversation,
            &mut handle,
        )
    };
    if started != PAM_SUCCESS || handle.is_null() {
        return Err(format!("pam_start failed ({started})"));
    }
    // SAFETY: handle came from a successful pam_start.
    let result = unsafe { authenticate(handle, PAM_SILENT) };
    // SAFETY: balances pam_start once.
    unsafe { end(handle, result) };
    Ok(result == PAM_SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bad_service_name_falls_back_to_login() {
        // SAFETY: tests in this module do not read the environment concurrently.
        unsafe { std::env::set_var("DENIAL_PAM_SERVICE", "../etc/x") };
        assert_eq!(service(), "login");
        // SAFETY: as above.
        unsafe { std::env::set_var("DENIAL_PAM_SERVICE", "denial-lock") };
        assert_eq!(service(), "denial-lock");
        // SAFETY: as above.
        unsafe { std::env::remove_var("DENIAL_PAM_SERVICE") };
    }

    #[test]
    fn a_password_with_nul_is_never_the_account_password() {
        assert!(!check("nobody", "a\0b"));
    }
}
