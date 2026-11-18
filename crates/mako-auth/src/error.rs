use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XboxProblem {
    NoProfile,
    Region,
    AdultVerification,
    ChildAccount,
    Banned,
    Restricted,
    TermsNotAccepted,
    Other(u64),
}

impl XboxProblem {
    pub fn from_code(code: u64) -> Self {
        match code {
            2148916233 => Self::NoProfile,
            2148916235 => Self::Region,
            2148916236 | 2148916237 => Self::AdultVerification,
            2148916238 => Self::ChildAccount,
            2148916227 => Self::Banned,
            2148916229 => Self::Restricted,
            2148916234 => Self::TermsNotAccepted,
            other => Self::Other(other),
        }
    }

    fn message(self) -> String {
        match self {
            Self::NoProfile => "This Microsoft account has no Xbox profile yet. Sign in once on xbox.com or minecraft.net to create it, then try again.".into(),
            Self::Region => "Xbox Live is not available in this account's country or region.".into(),
            Self::AdultVerification => "This account needs adult verification on the Xbox website before it can play.".into(),
            Self::ChildAccount => "This is a child account. An adult must add it to a Microsoft family before it can play.".into(),
            Self::Banned => "This account is banned from Xbox Live.".into(),
            Self::Restricted => "Online play is blocked for this account by its Xbox privacy or family settings.".into(),
            Self::TermsNotAccepted => "This account has not accepted the Xbox terms yet. Sign in on xbox.com once, then try again.".into(),
            Self::Other(code) => format!("Xbox Live refused the sign-in (error {code})."),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AuthError {
    #[error("Microsoft sign-in is not set up in this build.")]
    NotConfigured,
    #[error("The network client could not start.")]
    Setup,
    #[error("Could not reach the Microsoft or Mojang servers. Check your internet connection.")]
    Offline,
    #[error("Sign-in was cancelled.")]
    Cancelled,
    #[error("Sign-in was declined in the browser.")]
    Declined,
    #[error("The sign-in code expired. Start again.")]
    CodeExpired,
    #[error("Could not start browser sign-in. Try signing in via link.")]
    BrowserUnavailable,
    #[error("Browser sign-in did not finish. Try again or sign in via link.")]
    BrowserExpired,
    #[error("Your Microsoft sign-in expired. Sign in again.")]
    SignInExpired,
    #[error("{}", .0.message())]
    Xbox(XboxProblem),
    #[error("Mojang refused Minecraft sign-in for this app. Update the launcher and try again.")]
    NotApproved,
    #[error("Too many sign-in attempts. Wait a few minutes and try again.")]
    RateLimited,
    #[error("This Microsoft account does not own Minecraft: Java Edition.")]
    NoLicence,
    #[error(
        "This account owns Minecraft but has no Minecraft profile yet. Create one on minecraft.net first."
    )]
    NoProfile,
    #[error("Your Minecraft session is no longer valid. Restart the game from the launcher.")]
    InvalidSession,
    #[error("Multiplayer is turned off for this account in its Xbox privacy settings.")]
    MultiplayerDisabled,
    #[error("This account is banned from online play.")]
    Banned,
    #[error("Unexpected answer from {0}.")]
    Unexpected(&'static str),
    #[error("{service} answered with error {status}.")]
    Status { service: &'static str, status: u16 },
}
