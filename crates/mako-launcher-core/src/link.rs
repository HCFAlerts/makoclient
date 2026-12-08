use std::io::{self, BufRead, Read, Write};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use mako_auth::GameSession;
use mako_auth::channel::{
    AccountInfo, AddProgress, MAX_LISTED_ACCOUNTS, READY_LINE, Reply, Request,
};

const MAX_LINE: u64 = 64 * 1024;
const READY_TIMEOUT: Duration = Duration::from_secs(2);

pub trait Provider: Send + Sync {
    fn accounts(&self) -> Vec<AccountInfo>;
    fn session(&self, uuid: &str) -> Result<GameSession, String>;
    fn add_account(&self, code: bool) -> Result<(), String>;
    fn add_progress(&self) -> Result<AddProgress, String>;
    fn cancel_add(&self);
    fn remove_account(&self, uuid: &str) -> Result<(), String>;
}

fn listed(provider: &dyn Provider, id: u32) -> Reply {
    let mut accounts = provider.accounts();
    accounts.truncate(MAX_LISTED_ACCOUNTS);
    Reply::Accounts { id, accounts }
}

fn progress(provider: &dyn Provider, id: u32) -> Reply {
    match provider.add_progress() {
        Ok(progress) => Reply::Adding { id, progress },
        Err(message) => Reply::failed(id, &message),
    }
}

pub fn answer(provider: &dyn Provider, request: Request) -> Reply {
    match request {
        Request::Accounts { id } => listed(provider, id),
        Request::Switch { id, uuid } => match provider.session(&uuid) {
            Ok(session) => Reply::Session { id, session },
            Err(message) => Reply::failed(id, &message),
        },
        Request::AddAccount { id, code } => match provider.add_account(code) {
            Ok(()) => progress(provider, id),
            Err(message) => Reply::failed(id, &message),
        },
        Request::AddStatus { id } => progress(provider, id),
        Request::CancelAdd { id } => {
            provider.cancel_add();
            listed(provider, id)
        }
        Request::RemoveAccount { id, uuid } => match provider.remove_account(&uuid) {
            Ok(()) => listed(provider, id),
            Err(message) => Reply::failed(id, &message),
        },
    }
}

pub fn serve_client<W: Write + Send + 'static>(
    mut output: impl BufRead,
    replies: W,
    provider: &dyn Provider,
    mut log: impl Write,
) {
    let (ready, wait) = channel::<Sender<W>>();
    std::thread::spawn(move || {
        if let Ok(keep_open) = wait.recv_timeout(READY_TIMEOUT) {
            let _ = keep_open.send(replies);
        }
    });

    let mut line = Vec::new();
    loop {
        line.clear();
        match output.by_ref().take(MAX_LINE).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) if line == READY_LINE => break,
            Ok(_) => {
                if log.write_all(&line).is_err() {
                    return;
                }
            }
        }
    }
    let (keep_open, input) = channel();
    if ready.send(keep_open).is_ok()
        && let Ok(replies) = input.recv()
    {
        serve(output, replies, provider, log);
    } else {
        let _ = io::copy(&mut output, &mut log);
    }
}

fn serve(
    mut output: impl BufRead,
    mut replies: impl Write,
    provider: &dyn Provider,
    mut log: impl Write,
) {
    let mut line = Vec::new();
    let mut open = true;
    loop {
        line.clear();
        match output.by_ref().take(MAX_LINE).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        match Request::parse(&line) {
            Some(request) if open => {
                open = answer(provider, request).write_to(&mut replies).is_ok();
            }
            Some(request) => {
                let _ = writeln!(log, "account request {} ignored", request.id());
            }
            None => {
                if log.write_all(&line).is_err() {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::BufReader;
    use std::sync::Mutex;

    use mako_auth::Secret;

    use super::*;

    const NOTCH: &str = "069a79f444e94726a5befca90e38aaf5";
    const JEB: &str = "853c80ef3c3749fdaa49938b674adae6";
    const TOKEN: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJqZWIifQ.c2lnbmF0dXJlLXRva2Vu";

    #[derive(Default)]
    struct Fake {
        asked: Mutex<Vec<String>>,
        added: Mutex<Vec<bool>>,
        removed: Mutex<Vec<String>>,
        cancelled: Mutex<u32>,
        progress: Mutex<Vec<Result<AddProgress, String>>>,
    }

    impl Provider for Fake {
        fn accounts(&self) -> Vec<AccountInfo> {
            [(NOTCH, "Notch", true), (JEB, "jeb_", false)]
                .into_iter()
                .chain(std::iter::repeat_n((JEB, "jeb_", false), 20))
                .map(|(uuid, name, active)| AccountInfo {
                    uuid: uuid.into(),
                    name: name.into(),
                    active,
                })
                .collect()
        }

        fn session(&self, uuid: &str) -> Result<GameSession, String> {
            self.asked.lock().unwrap().push(uuid.into());
            if uuid == JEB {
                Ok(GameSession {
                    name: "jeb_".into(),
                    uuid: JEB.into(),
                    access_token: Secret::new(TOKEN.into()),
                })
            } else {
                Err("That account is not in the list.".into())
            }
        }

        fn add_account(&self, code: bool) -> Result<(), String> {
            self.added.lock().unwrap().push(code);
            Ok(())
        }

        fn add_progress(&self) -> Result<AddProgress, String> {
            let mut steps = self.progress.lock().unwrap();
            if steps.len() > 1 {
                steps.remove(0)
            } else {
                steps.first().cloned().unwrap_or(Ok(AddProgress::Starting))
            }
        }

        fn cancel_add(&self) {
            *self.cancelled.lock().unwrap() += 1;
        }

        fn remove_account(&self, uuid: &str) -> Result<(), String> {
            if uuid == JEB {
                self.removed.lock().unwrap().push(uuid.into());
                Ok(())
            } else {
                Err("That account is not in the list.".into())
            }
        }
    }

    fn request(request: Request) -> Vec<u8> {
        let mut line = Vec::new();
        request.write_to(&mut line).unwrap();
        line
    }

    #[test]
    fn requests_get_replies_and_other_output_goes_to_the_log() {
        let mut output = b"starting\n".to_vec();
        output.extend(request(Request::Accounts { id: 1 }));
        output.extend(b"frame 10\n");
        output.extend(request(Request::Switch {
            id: 2,
            uuid: JEB.into(),
        }));
        output.extend(request(Request::Switch {
            id: 3,
            uuid: "ffffffffffffffffffffffffffffffff".into(),
        }));
        output.extend(b"{\"request\":\"switch\",\"id\":4,\"uuid\":\"../../etc\"}\n");
        let (mut replies, mut log, fake) = (Vec::new(), Vec::new(), Fake::default());
        serve(&output[..], &mut replies, &fake, &mut log);

        let mut replies = BufReader::new(&replies[..]);
        let Some(Reply::Accounts { id: 1, accounts }) = Reply::read_from(&mut replies).unwrap()
        else {
            panic!("expected the account list");
        };
        assert_eq!(accounts.len(), MAX_LISTED_ACCOUNTS);
        assert_eq!(
            (accounts[0].name.as_str(), accounts[0].active),
            ("Notch", true)
        );
        let Some(Reply::Session { id: 2, session }) = Reply::read_from(&mut replies).unwrap()
        else {
            panic!("expected a session");
        };
        assert_eq!(
            (session.uuid.as_str(), session.access_token.expose()),
            (JEB, TOKEN)
        );
        assert_eq!(
            Reply::read_from(&mut replies).unwrap(),
            Some(Reply::failed(3, "That account is not in the list."))
        );
        assert_eq!(Reply::read_from(&mut replies).unwrap(), None);
        assert_eq!(
            *fake.asked.lock().unwrap(),
            [JEB, "ffffffffffffffffffffffffffffffff"]
        );

        let log = String::from_utf8(log).unwrap();
        assert_eq!(
            log,
            "starting\nframe 10\n{\"request\":\"switch\",\"id\":4,\"uuid\":\"../../etc\"}\n"
        );
        assert!(!log.contains(TOKEN));
    }

    #[test]
    fn adding_and_removing_accounts_go_through_the_provider() {
        let fake = Fake::default();
        *fake.progress.lock().unwrap() = vec![
            Ok(AddProgress::Browser),
            Ok(AddProgress::Checking),
            Err("Sign-in was cancelled.".into()),
        ];
        let reply = |request| answer(&fake, request);
        assert_eq!(
            reply(Request::AddAccount { id: 1, code: true }),
            Reply::Adding {
                id: 1,
                progress: AddProgress::Browser
            }
        );
        assert_eq!(*fake.added.lock().unwrap(), [true]);
        assert_eq!(
            reply(Request::AddStatus { id: 2 }),
            Reply::Adding {
                id: 2,
                progress: AddProgress::Checking
            }
        );
        assert_eq!(
            reply(Request::AddStatus { id: 3 }),
            Reply::failed(3, "Sign-in was cancelled.")
        );
        let Reply::Accounts { id: 4, accounts } = reply(Request::CancelAdd { id: 4 }) else {
            panic!("expected the account list");
        };
        assert_eq!(accounts.len(), MAX_LISTED_ACCOUNTS);
        assert_eq!(*fake.cancelled.lock().unwrap(), 1);
        assert!(matches!(
            reply(Request::RemoveAccount {
                id: 5,
                uuid: JEB.into()
            }),
            Reply::Accounts { id: 5, .. }
        ));
        assert_eq!(*fake.removed.lock().unwrap(), [JEB]);
        assert_eq!(
            reply(Request::RemoveAccount {
                id: 6,
                uuid: NOTCH.into()
            }),
            Reply::failed(6, "That account is not in the list.")
        );
    }
    #[test]
    fn a_closed_reply_pipe_keeps_the_log_flowing_without_tokens() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut output = request(Request::Switch {
            id: 1,
            uuid: JEB.into(),
        });
        output.extend(request(Request::Switch {
            id: 2,
            uuid: JEB.into(),
        }));
        output.extend(b"still logging\n");
        let mut log = Vec::new();
        serve(&output[..], Closed, &Fake::default(), &mut log);
        let log = String::from_utf8(log).unwrap();
        assert_eq!(log, "account request 2 ignored\nstill logging\n");
        assert!(!log.contains(TOKEN));
    }
}
