//! Why a Polkit request failed, in words for the person who asked. pkexec
//! reports its own failures on stderr with exit status 126 or 127
//! (polkit 126, `src/programs/pkexec.c`); anything else is the helper's.

/// A known reason the password request or the helper did not run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthFailure {
    /// Polkit refused: a wrong password, or an account that may not do this.
    NotAuthorized,
    /// The person closed the password request.
    Dismissed,
    /// No Polkit agent runs in this session to ask for the password.
    NoAgent,
    /// pkexec found no helper at the installed path.
    HelperMissing,
    /// pkexec is installed without its setuid bit.
    NotSetuid,
    /// pkexec is not installed.
    NoPkexec,
}
impl std::fmt::Display for AuthFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Short enough for one line of a phone's notice.
        f.write_str(match self {
            Self::NotAuthorized => "Not allowed. Nothing changed.",
            Self::Dismissed => "Password request cancelled. Nothing changed.",
            Self::NoAgent => "No password prompt is running. Nothing changed.",
            Self::HelperMissing => "The Tasks helper is not installed.",
            Self::NotSetuid => "pkexec is not set up: it must be setuid root.",
            Self::NoPkexec => "pkexec is not installed.",
        })
    }
}
/// The failure pkexec reported, or None when the helper itself failed.
pub(crate) fn classify(status: Option<i32>, stderr: &str) -> Option<AuthFailure> {
    if !matches!(status, Some(126 | 127)) {
        return None;
    }
    let says = |text: &str| stderr.contains(text);
    Some(if says("must be setuid root") {
        AuthFailure::NotSetuid
    } else if says("Request dismissed") {
        AuthFailure::Dismissed
    } else if says("Not authorized") {
        AuthFailure::NotAuthorized
    } else if says("No authentication agent found") {
        AuthFailure::NoAgent
    } else if says("Cannot run program") {
        AuthFailure::HelperMissing
    } else {
        return None;
    })
}
#[test]
fn pkexec_failures_read_as_sentences() {
    let helper = "/usr/lib/denial-apps/denial-procs-helper";
    for (status, stderr, failure) in [
        (
            126,
            "Error executing command as another user: Not authorized\n\nThis incident has been reported.\n",
            AuthFailure::NotAuthorized,
        ),
        (
            126,
            "Error executing command as another user: Request dismissed\n",
            AuthFailure::Dismissed,
        ),
        (
            127,
            "Error executing command as another user: No authentication agent found.\n",
            AuthFailure::NoAgent,
        ),
        (
            127,
            &format!("Cannot run program {helper}: No such file or directory\n"),
            AuthFailure::HelperMissing,
        ),
        (127, "pkexec must be setuid root\n", AuthFailure::NotSetuid),
    ] {
        assert_eq!(classify(Some(status), stderr), Some(failure), "{stderr}");
        assert!(failure.to_string().len() <= 50, "{failure}");
    }
    // The helper's own errors keep their text.
    assert_eq!(
        classify(Some(1), "Skipped changed or missing processes: [4]"),
        None
    );
    assert_eq!(classify(Some(127), "something else"), None);
}
