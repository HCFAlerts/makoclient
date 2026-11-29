use std::io::{BufRead, Write};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use mako_auth::channel::{AccountInfo, AddProgress, Reply, Request};
use mako_auth::{GameSession, HandoffError};

#[derive(Debug)]
pub enum LinkEvent {
    Accounts(Vec<AccountInfo>),
    Session(GameSession),
    Adding(AddProgress),
    Failed(String),
    Closed,
}

pub struct LauncherLink {
    out: Box<dyn Write + Send>,
    replies: Receiver<Reply>,
    next_id: u32,
    pending: Option<u32>,
    closed: bool,
    adding: bool,
    removing: bool,
    status_every: Duration,
    status_sent: Instant,
}

const STATUS_EVERY: Duration = Duration::from_millis(700);

impl LauncherLink {
    #[cfg(test)]
    pub(crate) fn with_reply(reply: Reply) -> Self {
        let id = reply.id();
        let (sender, replies) = channel();
        sender.send(reply).unwrap();
        Self {
            out: Box::new(std::io::sink()),
            replies,
            next_id: id,
            pending: Some(id),
            closed: false,
            adding: false,
            removing: false,
            status_every: STATUS_EVERY,
            status_sent: Instant::now(),
        }
    }

    pub fn stdio() -> Self {
        Self::spawn(|| std::io::stdin().lock(), Box::new(std::io::stdout()))
    }

    pub fn spawn<R: BufRead>(
        input: impl FnOnce() -> R + Send + 'static,
        out: Box<dyn Write + Send>,
    ) -> Self {
        let (sender, replies) = channel();
        std::thread::spawn(move || {
            let mut input = input();
            loop {
                match Reply::read_from(&mut input) {
                    Ok(Some(reply)) => {
                        log::debug!("launcher reply {}", reply.id());
                        if sender.send(reply).is_err() {
                            break;
                        }
                    }
                    Ok(None) | Err(HandoffError::Io(_)) => break,
                    Err(error) => log::warn!("ignored a message from the launcher: {error}"),
                }
            }
        });
        Self {
            out,
            replies,
            next_id: 0,
            pending: None,
            closed: false,
            adding: false,
            removing: false,
            status_every: STATUS_EVERY,
            status_sent: Instant::now(),
        }
    }

    pub fn is_open(&self) -> bool {
        !self.closed
    }

    pub fn request_accounts(&mut self) -> Result<(), String> {
        let id = self.take_id();
        self.send(Request::Accounts { id })
    }

    pub fn switch(&mut self, account: &AccountInfo) -> Result<(), String> {
        log::info!("asking the launcher to sign in as {}", account.name);
        let id = self.take_id();
        self.send(Request::Switch {
            id,
            uuid: account.uuid.clone(),
        })
    }

    pub fn add_account(&mut self, code: bool) -> Result<(), String> {
        log::info!("asking the launcher to add an account");
        let id = self.take_id();
        self.send(Request::AddAccount { id, code })?;
        self.adding = true;
        self.status_sent = Instant::now();
        Ok(())
    }

    pub fn cancel_add(&mut self) -> Result<(), String> {
        self.adding = false;
        let id = self.take_id();
        self.send(Request::CancelAdd { id })
    }

    pub fn remove(&mut self, account: &AccountInfo) -> Result<(), String> {
        log::info!("asking the launcher to remove {}", account.name);
        let id = self.take_id();
        self.send(Request::RemoveAccount {
            id,
            uuid: account.uuid.clone(),
        })?;
        self.removing = true;
        Ok(())
    }

    fn ask_status(&mut self) {
        if !self.adding || self.pending.is_some() || self.status_sent.elapsed() < self.status_every
        {
            return;
        }
        self.status_sent = Instant::now();
        let id = self.take_id();
        if self.send(Request::AddStatus { id }).is_err() {
            self.adding = false;
        }
    }

    pub fn poll(&mut self) -> Option<LinkEvent> {
        if self.closed {
            return None;
        }
        loop {
            match self.replies.try_recv() {
                Ok(reply) if Some(reply.id()) != self.pending => continue,
                Ok(reply) => {
                    self.pending = None;
                    return Some(match reply {
                        Reply::Accounts { accounts, .. } => {
                            self.adding = false;
                            self.removing = false;
                            LinkEvent::Accounts(accounts)
                        }
                        Reply::Adding { progress, .. } => {
                            self.adding = progress != AddProgress::Done;
                            LinkEvent::Adding(progress)
                        }
                        Reply::Session { session, .. } => {
                            log::info!("the launcher signed in {}", session.name);
                            LinkEvent::Session(session)
                        }
                        Reply::Failed { message, .. } => {
                            let message = mako_auth::redact(&message);
                            log::warn!(
                                "the launcher could not finish the account request: {message}"
                            );
                            self.adding = false;
                            if std::mem::take(&mut self.removing) {
                                let _ = self.request_accounts();
                            }
                            LinkEvent::Failed(message)
                        }
                    });
                }
                Err(TryRecvError::Empty) => {
                    self.ask_status();
                    return None;
                }
                Err(TryRecvError::Disconnected) => {
                    log::info!("the launcher closed the account channel");
                    self.closed = true;
                    self.pending = None;
                    return Some(LinkEvent::Closed);
                }
            }
        }
    }

    fn take_id(&mut self) -> u32 {
        self.next_id = self.next_id.wrapping_add(1);
        self.next_id
    }

    fn send(&mut self, request: Request) -> Result<(), String> {
        if self.closed {
            return Err(CLOSED.into());
        }
        let id = request.id();
        match request.write_to(&mut self.out) {
            Ok(()) => {
                self.pending = Some(id);
                Ok(())
            }
            Err(error) => {
                log::warn!("cannot reach the launcher: {error}");
                Err(CLOSED.into())
            }
        }
    }
}

pub const CLOSED: &str = "The launcher is not running, so accounts cannot be switched here.";

#[cfg(test)]
mod tests {
    use std::io::{BufReader, PipeReader, PipeWriter};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    use mako_auth::Secret;

    use super::*;

    const NOTCH: &str = "069a79f444e94726a5befca90e38aaf5";
    const JEB: &str = "853c80ef3c3749fdaa49938b674adae6";
    const TOKEN: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJqZWJfIn0.dGhpcy1pcy1hLXNpZ25hdHVyZQ";

    struct StrictLogger {
        lines: Mutex<Vec<String>>,
    }

    impl log::Log for StrictLogger {
        fn enabled(&self, metadata: &log::Metadata) -> bool {
            metadata
                .target()
                .starts_with(module_path!().trim_end_matches("::tests"))
        }

        fn log(&self, record: &log::Record) {
            if !self.enabled(record.metadata()) {
                return;
            }
            let line = format!("{} {}", record.level(), record.args());
            assert!(
                !line.contains(TOKEN) && mako_auth::redact(&line) == line,
                "a token-shaped string reached the log: {line}"
            );
            if let Ok(mut lines) = self.lines.lock() {
                lines.push(line);
            }
        }

        fn flush(&self) {}
    }

    fn logger() -> &'static StrictLogger {
        static LOGGER: OnceLock<&'static StrictLogger> = OnceLock::new();
        LOGGER.get_or_init(|| {
            let logger: &'static StrictLogger = Box::leak(Box::new(StrictLogger {
                lines: Mutex::new(Vec::new()),
            }));
            let _ = log::set_logger(logger);
            log::set_max_level(log::LevelFilter::Trace);
            logger
        })
    }

    #[test]
    fn the_strict_logger_rejects_token_shaped_lines() {
        let logger = logger();
        let caught = std::panic::catch_unwind(|| {
            log::Log::log(
                logger,
                &log::Record::builder()
                    .target(module_path!())
                    .args(format_args!("token {TOKEN}"))
                    .build(),
            );
        });
        assert!(caught.is_err());
    }

    fn launcher() -> (LauncherLink, BufReader<PipeReader>, PipeWriter) {
        let (to_client, from_launcher) = std::io::pipe().unwrap();
        let (requests, from_client) = std::io::pipe().unwrap();
        let link = LauncherLink::spawn(move || BufReader::new(to_client), Box::new(from_client));
        (link, BufReader::new(requests), from_launcher)
    }

    fn wait(link: &mut LauncherLink) -> LinkEvent {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(event) = link.poll() {
                return event;
            }
            assert!(Instant::now() < deadline, "no reply from the fake launcher");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn next_request(requests: &mut BufReader<PipeReader>) -> Request {
        let mut line = Vec::new();
        requests.read_until(b'\n', &mut line).unwrap();
        Request::parse(&line).unwrap()
    }

    #[test]
    fn the_client_lists_accounts_and_switches_without_logging_the_token() {
        let logger = logger();
        let (mut link, mut requests, mut replies) = launcher();
        assert!(link.poll().is_none());

        link.request_accounts().unwrap();
        let Request::Accounts { id } = next_request(&mut requests) else {
            panic!("expected an account request");
        };
        let accounts = vec![
            AccountInfo {
                uuid: NOTCH.into(),
                name: "Notch".into(),
                active: true,
            },
            AccountInfo {
                uuid: JEB.into(),
                name: "jeb_".into(),
                active: false,
            },
        ];
        Reply::Accounts {
            id,
            accounts: accounts.clone(),
        }
        .write_to(&mut replies)
        .unwrap();
        let LinkEvent::Accounts(listed) = wait(&mut link) else {
            panic!("expected the account list");
        };
        assert_eq!(listed, accounts);

        link.switch(&listed[1]).unwrap();
        let Request::Switch { id, uuid } = next_request(&mut requests) else {
            panic!("expected a switch request");
        };
        assert_eq!(uuid, JEB);
        Reply::failed(id.wrapping_sub(1), "stale")
            .write_to(&mut replies)
            .unwrap();
        Reply::Session {
            id,
            session: GameSession {
                name: "jeb_".into(),
                uuid: JEB.into(),
                access_token: Secret::new(TOKEN.into()),
            },
        }
        .write_to(&mut replies)
        .unwrap();
        let event = wait(&mut link);
        assert!(!format!("{event:?}").contains(TOKEN));
        let LinkEvent::Session(session) = event else {
            panic!("expected a session, got {event:?}");
        };
        assert_eq!(session.access_token.expose(), TOKEN);

        link.switch(&listed[0]).unwrap();
        let id = next_request(&mut requests).id();
        Reply::failed(id, &format!("refused access_token={TOKEN}"))
            .write_to(&mut replies)
            .unwrap();
        let LinkEvent::Failed(message) = wait(&mut link) else {
            panic!("expected a failure");
        };
        assert!(!message.contains(TOKEN));

        drop(replies);
        assert!(matches!(wait(&mut link), LinkEvent::Closed));
        assert!(!link.is_open());
        assert_eq!(link.request_accounts(), Err(CLOSED.to_string()));

        let lines = logger.lines.lock().unwrap();
        assert!(lines.iter().any(|line| line.contains("launcher reply")));
        assert!(lines.iter().any(|line| line.contains("signed in jeb_")));
        assert!(lines.iter().all(|line| !line.contains(TOKEN)));
    }

    #[test]
    fn invalid_launcher_lines_are_skipped() {
        let _ = logger();
        let (mut link, mut requests, mut replies) = launcher();
        link.request_accounts().unwrap();
        let id = next_request(&mut requests).id();
        replies.write_all(b"not json\n").unwrap();
        Reply::Accounts {
            id,
            accounts: Vec::new(),
        }
        .write_to(&mut replies)
        .unwrap();
        assert!(matches!(wait(&mut link), LinkEvent::Accounts(list) if list.is_empty()));
    }

    #[test]
    fn adding_an_account_polls_the_launcher_until_it_is_done() {
        let _ = logger();
        let (mut link, mut requests, mut replies) = launcher();
        link.status_every = Duration::ZERO;
        link.add_account(false).unwrap();
        let Request::AddAccount { id, code: false } = next_request(&mut requests) else {
            panic!("expected an add request");
        };
        Reply::Adding {
            id,
            progress: AddProgress::Browser,
        }
        .write_to(&mut replies)
        .unwrap();
        assert!(matches!(
            wait(&mut link),
            LinkEvent::Adding(AddProgress::Browser)
        ));
        let Request::AddStatus { id } = poll_until_request(&mut link, &mut requests) else {
            panic!("expected a status request");
        };
        Reply::Adding {
            id,
            progress: AddProgress::Done,
        }
        .write_to(&mut replies)
        .unwrap();
        assert!(matches!(
            wait(&mut link),
            LinkEvent::Adding(AddProgress::Done)
        ));
        assert!(!link.adding);
        assert!(link.poll().is_none());
    }

    fn poll_until_request(
        link: &mut LauncherLink,
        requests: &mut BufReader<PipeReader>,
    ) -> Request {
        assert!(link.poll().is_none());
        next_request(requests)
    }

    #[test]
    fn a_failed_sign_in_stops_polling_and_a_failed_removal_refreshes_the_list() {
        let _ = logger();
        let (mut link, mut requests, mut replies) = launcher();
        link.status_every = Duration::ZERO;
        link.add_account(true).unwrap();
        let id = next_request(&mut requests).id();
        Reply::failed(id, "Sign-in expired")
            .write_to(&mut replies)
            .unwrap();
        assert!(matches!(wait(&mut link), LinkEvent::Failed(_)));
        assert!(!link.adding);

        let account = AccountInfo {
            uuid: JEB.into(),
            name: "jeb_".into(),
            active: false,
        };
        link.remove(&account).unwrap();
        let Request::RemoveAccount { id, uuid } = next_request(&mut requests) else {
            panic!("expected a remove request");
        };
        assert_eq!(uuid, JEB);
        Reply::failed(id, "The saved sign-in could not be removed.")
            .write_to(&mut replies)
            .unwrap();
        assert!(matches!(wait(&mut link), LinkEvent::Failed(_)));
        assert!(matches!(
            next_request(&mut requests),
            Request::Accounts { .. }
        ));
    }

    #[test]
    fn cancelling_an_add_asks_for_the_list_and_stops_polling() {
        let _ = logger();
        let (mut link, mut requests, _replies) = launcher();
        link.add_account(false).unwrap();
        next_request(&mut requests);
        link.cancel_add().unwrap();
        assert!(!link.adding);
        assert!(matches!(
            next_request(&mut requests),
            Request::CancelAdd { .. }
        ));
    }
}
