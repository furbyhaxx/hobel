//! AAudio PCM sink, driven by the common audio worker and ring buffer.

use super::route::android::{preferred, Active};
use super::{AudioBackend, AudioOutputError, SinkDevice, SinkError, ValidatedSpec};
use crate::aaudio::{Config, Error, Stream};

pub(super) fn open(spec: &ValidatedSpec) -> Result<Box<dyn SinkDevice>, AudioOutputError> {
    let config = Config {
        format: spec.format,
        rate: spec.sample_rate,
        channels: spec.channels,
    };
    let device = preferred();
    let stream =
        Stream::output(config, device).map_err(|e| AudioOutputError::OpenFailed(e.to_string()))?;
    Ok(Box::new(Sink {
        config,
        device,
        state: State::Open(stream),
    }))
}

enum State {
    Closed,
    Open(Stream),
    Running {
        stream: Stream,
        _active: Option<Active>,
    },
}

struct Sink {
    config: Config,
    device: Option<i32>,
    state: State,
}

impl Sink {
    fn write_once(&mut self, pcm: &[u8]) -> Result<usize, Error> {
        let device = preferred();
        if device != self.device {
            self.state = State::Closed;
            self.device = device;
        }
        if let State::Running { stream, .. } = &mut self.state {
            return stream.write(pcm);
        }
        let mut stream = match std::mem::replace(&mut self.state, State::Closed) {
            State::Open(stream) => stream,
            State::Closed => Stream::output(self.config, device)?,
            State::Running { .. } => unreachable!(),
        };
        stream.start()?;
        let active = Active::new(stream.device_id());
        self.state = State::Running {
            stream,
            _active: active,
        };
        let State::Running { stream, .. } = &mut self.state else {
            unreachable!()
        };
        stream.write(pcm)
    }
}

impl SinkDevice for Sink {
    fn backend(&self) -> AudioBackend {
        AudioBackend::AAudio
    }

    fn write(&mut self, pcm: &[u8]) -> Result<usize, SinkError> {
        match self.write_once(pcm) {
            Err(e) if e.disconnected() => {
                self.state = State::Closed;
                match self.write_once(pcm) {
                    Ok(n) => Ok(n),
                    Err(_) if self.device.is_some() => {
                        // A previously selected route (for example a Bluetooth headset) disconnected;
                        // clear the stale preference and fall back to the system default route.
                        super::route::android::clear_preferred();
                        self.device = None;
                        self.state = State::Closed;
                        self.write_once(pcm)
                            .map_err(|e| SinkError::Lost(e.to_string()))
                    }
                    Err(e) => Err(SinkError::Lost(e.to_string())),
                }
            }
            result => result.map_err(|e| SinkError::Lost(e.to_string())),
        }
    }

    fn latency_frames(&mut self) -> Result<u64, SinkError> {
        let State::Running { stream, .. } = &mut self.state else {
            return Ok(0);
        };
        match stream.queued() {
            Err(e) if e.disconnected() => {
                self.state = State::Closed;
                Ok(0)
            }
            result => result.map_err(|e| SinkError::Lost(e.to_string())),
        }
    }

    fn flush(&mut self) -> Result<(), SinkError> {
        self.state = State::Closed;
        Ok(())
    }
}
