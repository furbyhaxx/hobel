use std::collections::VecDeque;

use super::{Handler, PushError, PushMessage, PushStatus, Registration, Reply};

const MAX_EARLY_MESSAGES: usize = 32;
const MAX_EARLY_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Attempt(u64);

enum Phase {
    Idle(PushStatus),
    Registering(Reply<Registration>),
    Unregistering(Reply<bool>),
}

pub(super) struct State {
    phase: Phase,
    latest: Attempt,
    on_token: Option<Handler<PushStatus>>,
    on_message: Option<Handler<PushMessage>>,
    early: VecDeque<PushMessage>,
}

impl State {
    pub(super) const fn new() -> Self {
        Self {
            phase: Phase::Idle(PushStatus::Unregistered),
            latest: Attempt(0),
            on_token: None,
            on_message: None,
            early: VecDeque::new(),
        }
    }

    pub(super) fn status(&self) -> PushStatus {
        match &self.phase {
            Phase::Idle(status) => status.clone(),
            Phase::Registering(_) => PushStatus::Registering,
            Phase::Unregistering(_) => PushStatus::Unregistered,
        }
    }

    fn advance(&mut self) -> Attempt {
        let Some(next) = self.latest.0.checked_add(1) else {
            panic!("push attempt sequence exhausted");
        };
        self.latest.0 = next;
        self.latest
    }

    pub(super) fn registering(&self, attempt: Attempt) -> bool {
        self.latest == attempt && matches!(self.phase, Phase::Registering(_))
    }

    pub(super) fn unregistering(&self, attempt: Attempt) -> bool {
        self.latest == attempt && matches!(self.phase, Phase::Unregistering(_))
    }
}

pub(super) enum Event {
    OnToken(Handler<PushStatus>),
    OnMessage(Handler<PushMessage>),
    Register {
        key: [u8; 65],
        reply: Reply<Registration>,
    },
    RegistrationFinished(Attempt, Registration),
    Unregister(Reply<bool>),
    UnregistrationFinished(Attempt, bool),
    HostStatus(PushStatus),
    Message(PushMessage),
}

pub(super) enum Effect {
    Status(Handler<PushStatus>, PushStatus),
    Message(Handler<PushMessage>, PushMessage),
    DropTokenHandler(Handler<PushStatus>),
    DropMessageHandler(Handler<PushMessage>),
    Subscribe(Attempt, [u8; 65]),
    RegistrationReply(Reply<Registration>, Registration),
    Unsubscribe(Attempt),
    UnregisterReply(Reply<bool>, bool),
}

fn registration_status(result: &Registration) -> PushStatus {
    match result {
        Ok(subscription) => PushStatus::Registered(subscription.clone()),
        Err(PushError::PermissionDenied) => PushStatus::Denied,
        Err(PushError::Unsupported) => PushStatus::Unsupported,
        Err(error) => PushStatus::Failed(error.to_string()),
    }
}

fn superseded(phase: Phase) -> Option<Effect> {
    match phase {
        Phase::Registering(reply) => Some(Effect::RegistrationReply(
            reply,
            Err(PushError::Failed("push registration superseded".into())),
        )),
        Phase::Unregistering(reply) => Some(Effect::UnregisterReply(reply, false)),
        Phase::Idle(_) => None,
    }
}

fn message_bytes(message: &PushMessage) -> usize {
    let fields = [&message.id, &message.title, &message.body];
    let bytes = fields
        .into_iter()
        .flatten()
        .fold(message.payload.capacity(), |sum, s| {
            sum.saturating_add(s.capacity())
        });
    message.info.iter().fold(
        bytes.saturating_add(
            message
                .info
                .capacity()
                .saturating_mul(size_of::<(String, String)>()),
        ),
        |sum, (key, value)| {
            sum.saturating_add(key.capacity())
                .saturating_add(value.capacity())
        },
    )
}

pub(super) fn step(state: &mut State, event: Event) -> Vec<Effect> {
    let mut effects = Vec::new();
    let mut finished = None;
    let phase = match event {
        Event::OnToken(handler) => {
            effects.push(Effect::Status(handler.clone(), state.status()));
            effects.extend(
                state
                    .on_token
                    .replace(handler)
                    .map(Effect::DropTokenHandler),
            );
            return effects;
        }
        Event::OnMessage(handler) => {
            effects.extend(
                state
                    .early
                    .drain(..)
                    .map(|msg| Effect::Message(handler.clone(), msg)),
            );
            effects.extend(
                state
                    .on_message
                    .replace(handler)
                    .map(Effect::DropMessageHandler),
            );
            return effects;
        }
        Event::Message(message) => {
            if let Some(handler) = &state.on_message {
                effects.push(Effect::Message(handler.clone(), message));
            } else if message_bytes(&message) <= MAX_EARLY_BYTES {
                if state.early.len() == MAX_EARLY_MESSAGES {
                    state.early.pop_front();
                }
                state.early.push_back(message);
            }
            return effects;
        }
        Event::Register { key, reply } => {
            finished = Some(Effect::Subscribe(state.advance(), key));
            Phase::Registering(reply)
        }
        Event::Unregister(reply) => {
            state.early.clear();
            finished = Some(Effect::Unsubscribe(state.advance()));
            Phase::Unregistering(reply)
        }
        Event::HostStatus(status) => {
            if status == PushStatus::Unregistered {
                state.early.clear();
            }
            Phase::Idle(status)
        }
        Event::RegistrationFinished(attempt, result) if state.registering(attempt) => {
            let previous =
                std::mem::replace(&mut state.phase, Phase::Idle(registration_status(&result)));
            if let Phase::Registering(reply) = previous {
                effects.extend(
                    state
                        .on_token
                        .as_ref()
                        .map(|f| Effect::Status(f.clone(), state.status())),
                );
                effects.push(Effect::RegistrationReply(reply, result));
            }
            return effects;
        }
        Event::UnregistrationFinished(attempt, ok) if state.unregistering(attempt) => {
            let previous =
                std::mem::replace(&mut state.phase, Phase::Idle(PushStatus::Unregistered));
            if let Phase::Unregistering(reply) = previous {
                effects.push(Effect::UnregisterReply(reply, ok));
            }
            return effects;
        }
        Event::RegistrationFinished(..) | Event::UnregistrationFinished(..) => return effects,
    };

    let before = state.status();
    let previous = std::mem::replace(&mut state.phase, phase);
    let after = state.status();
    if before != after {
        effects.extend(
            state
                .on_token
                .as_ref()
                .map(|f| Effect::Status(f.clone(), after)),
        );
    }
    effects.extend(superseded(previous));
    effects.extend(finished);
    effects
}
