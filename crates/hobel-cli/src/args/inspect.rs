use std::num::NonZeroU16;
use std::path::PathBuf;

use super::parse::{split_flag, value_or_next};
use super::{Command, InspectArgs, InspectQuery, InspectToken};
use crate::CliError;
use crate::inspect::actions::{
    Action, InlineAction, SemanticAction, Swipe, Target, bounded, coordinates, role, selector,
};
use crate::inspect::capture::{Burst, crop_rect};

#[derive(Default)]
pub(super) struct Endpoint {
    socket: Option<PathBuf>,
    device: Option<String>,
    port: Option<NonZeroU16>,
    pub(super) token: Option<InspectToken>,
}

impl Endpoint {
    pub(super) fn set(&mut self, flag: &str, value: &str) -> Result<(), CliError> {
        match flag {
            "--socket" => once(&mut self.socket, path(value, flag)?, flag),
            "--device" | "-d" => {
                if value.is_empty() || value.starts_with('-') || self.device.is_some() {
                    return Err(CliError::usage("--device needs one serial or device ID"));
                }
                self.device = Some(value.into());
                Ok(())
            }
            "--port" => once(
                &mut self.port,
                value
                    .parse()
                    .map_err(|_| CliError::usage("--port must be between 1 and 65535"))?,
                flag,
            ),
            "--token" => once(&mut self.token, InspectToken::new(value.into())?, flag),
            _ => unreachable!(),
        }
    }

    pub(super) fn is_live(&self) -> Result<bool, CliError> {
        if self.device.is_some() && self.socket.is_some() {
            return Err(CliError::usage("choose --socket or --device, not both"));
        }
        if self.port.is_some() && self.device.is_none() {
            return Err(CliError::usage(
                "--port needs --device; use --socket <port> for a local TCP listener",
            ));
        }
        Ok(self.device.is_some() || self.socket.is_some())
    }

    pub(super) fn into_args(self) -> InspectArgs {
        InspectArgs {
            socket: self.socket,
            device: self.device,
            port: self.port,
            token: self.token,
            ..InspectArgs::default()
        }
    }
}

pub(super) fn parse(args: &[String]) -> Result<Command, CliError> {
    let mut endpoint = Endpoint::default();
    let mut output = InspectArgs::default();
    let mut query = None;
    let mut capture = BurstFlags::default();
    let mut steps = None;
    let mut semantic = SemanticFlags::default();
    let mut i = 0;
    while i < args.len() {
        let (flag, inline) = split_flag(&args[i]);
        let has_value =
            inline.is_some() || args.get(i + 1).is_some_and(|arg| !arg.starts_with('-'));
        let mut value = || value_or_next(args, &mut i, flag, inline);
        match flag {
            "-h" | "--help" => return Ok(Command::Help(Some("inspect".into()))),
            "--socket" | "--device" | "-d" | "--port" | "--token" => {
                endpoint.set(flag, value()?)?
            }
            "--duration-ms" => once(
                &mut output.duration_ms,
                bounded(value()?, flag, 0..=59_000)?,
                flag,
            )?,
            "--highlight" => once(
                &mut output.highlight,
                nonempty(value()?, flag)?.into(),
                flag,
            )?,
            "--hover" => once(&mut output.hover, nonempty(value()?, flag)?.into(), flag)?,
            "--motion-scale" => {
                let raw = value()?;
                motion_scale(raw.parse().ok(), flag)?;
                once(&mut output.motion_scale, raw.into(), flag)?;
            }
            "--record" => primary(
                &mut query,
                InspectQuery::Record(bounded(value()?, flag, 1..=240)?),
            )?,
            "--gestures" if inline.is_none() && !output.gestures => output.gestures = true,
            "--gestures" => return Err(CliError::usage("use --gestures once without a value")),
            "--ui" if inline.is_none() => primary(&mut query, InspectQuery::Ui)?,
            "--snapshot" => primary(&mut query, InspectQuery::Snapshot)?,
            "--frames" if !has_value => {
                primary(&mut query, InspectQuery::Frames)?;
            }
            "--frames" => once(&mut capture.frames, bounded(value()?, flag, 1..=60)?, flag)?,
            "--pick" => {
                let raw = value()?;
                let (x, y) = raw
                    .split_once(',')
                    .ok_or_else(|| CliError::usage("--pick needs x,y"))?;
                if [x, y]
                    .iter()
                    .any(|n| !n.parse::<f32>().is_ok_and(f32::is_finite))
                {
                    return Err(CliError::usage("invalid --pick coordinate"));
                }
                primary(
                    &mut query,
                    InspectQuery::Pick {
                        x: x.into(),
                        y: y.into(),
                    },
                )?;
            }
            "--query" => primary(&mut query, InspectQuery::Query(selector(value()?)?))?,
            "--screenshot" | "--snap" => once(&mut output.screenshot, path(value()?, flag)?, flag)?,
            "--crop" => once(
                &mut output.crop,
                crop_rect(coordinates(value()?, flag)?)?,
                flag,
            )?,
            "--burst" => once(&mut capture.out, path(value()?, flag)?, flag)?,
            "--cols" => once(&mut capture.cols, bounded(value()?, flag, 1..=16)?, flag)?,
            "--gap" => once(&mut capture.gap, bounded(value()?, flag, 0..=64)?, flag)?,
            "--tap" | "--double-tap" => {
                let target = Target::parse(value()?)?;
                output.actions.push(
                    Action::Tap {
                        target,
                        double: flag == "--double-tap",
                    }
                    .into(),
                );
            }
            "--tap-text" | "--tap-role" => {
                let raw = value()?;
                let selector = if flag == "--tap-text" {
                    serde_json::json!({"text": nonempty(raw, flag)?})
                } else {
                    role(raw)?
                };
                output.actions.push(
                    Action::Tap {
                        target: Target::Selector(selector),
                        double: false,
                    }
                    .into(),
                );
            }
            "--swipe" => {
                let [x1, y1, x2, y2] = coordinates(value()?, flag)?;
                output
                    .actions
                    .push(Action::Swipe(Swipe::new([x1, y1], [x2, y2])).into());
            }
            "--steps" => once(&mut steps, bounded(value()?, flag, 1..=120)?, flag)?,
            "--scroll" => {
                let [x, y, dx, dy] = coordinates(value()?, flag)?;
                output.actions.push(
                    Action::Scroll {
                        target: Target::Point([x, y]),
                        dx,
                        dy,
                    }
                    .into(),
                );
            }
            "--type" => output.actions.push(Action::Type(value()?.into()).into()),
            "--key" => output.actions.push(Action::key_combo(value()?)?.into()),
            "--action" => {
                if semantic.kind.is_some() {
                    semantic.finish(&mut output.actions)?;
                }
                semantic.kind = Some(SemanticAction::parse(value()?)?);
                semantic.index = output.actions.len();
            }
            "--target" => once(&mut semantic.selector, selector(value()?)?, flag)?,
            "--value" => once(&mut semantic.value, value()?.into(), flag)?,
            "--script" => output
                .actions
                .push(InlineAction::Script(path(value()?, flag)?)),
            "--settle" | "--settle-ms" => {
                let timeout = if flag == "--settle" && !has_value {
                    crate::inspect::DEFAULT_SETTLE_MS
                } else {
                    bounded(value()?, flag, 0..=59_000)?
                };
                once(&mut output.settle_ms, timeout, flag)?;
            }
            _ => {
                return Err(CliError::usage(
                    "unknown inspect option; see hobel inspect --help",
                ));
            }
        }
        i += 1;
    }
    semantic.finish(&mut output.actions)?;
    endpoint.is_live()?;
    let mut has_swipe = false;
    for action in &mut output.actions {
        if let InlineAction::Input(Action::Swipe(swipe)) = action {
            has_swipe = true;
            swipe.configure(steps, output.duration_ms);
        }
    }
    if steps.is_some() && !has_swipe {
        return Err(CliError::usage("--steps needs --swipe"));
    }
    output.burst = capture.finish(output.crop, output.duration_ms)?;
    if output.crop.is_some() && output.screenshot.is_none() && output.burst.is_none() {
        return Err(CliError::usage("--crop needs --screenshot or --burst"));
    }
    let controls =
        output.highlight.is_some() || output.hover.is_some() || output.motion_scale.is_some();
    if output.duration_ms.is_some()
        && !controls
        && !output.gestures
        && !has_swipe
        && output.burst.is_none()
        && !matches!(query, Some(InspectQuery::Record(_)))
    {
        return Err(CliError::usage(
            "--duration-ms needs --record, --gestures, --burst, --swipe, or a temporary control",
        ));
    }
    if matches!(query, Some(InspectQuery::Ui)) && output != InspectArgs::default() {
        return Err(CliError::usage("--ui only accepts connection options"));
    }
    output.query = query.unwrap_or_else(|| {
        if controls
            || output.gestures
            || output.screenshot.is_some()
            || output.burst.is_some()
            || !output.actions.is_empty()
            || output.settle_ms.is_some()
        {
            InspectQuery::Controls
        } else {
            InspectQuery::Snapshot
        }
    });
    Ok(Command::Inspect(merge_endpoint(output, endpoint)))
}

fn merge_endpoint(mut args: InspectArgs, endpoint: Endpoint) -> InspectArgs {
    args.socket = endpoint.socket;
    args.device = endpoint.device;
    args.port = endpoint.port;
    args.token = endpoint.token;
    args
}

fn primary(query: &mut Option<InspectQuery>, next: InspectQuery) -> Result<(), CliError> {
    if query.replace(next).is_some() {
        return Err(CliError::usage(
            "choose only one of --snapshot, --pick, --frames (without a count), --record, or --query",
        ));
    }
    Ok(())
}

fn once<T>(slot: &mut Option<T>, value: T, flag: &str) -> Result<(), CliError> {
    if slot.replace(value).is_some() {
        return Err(CliError::usage(format!("{flag} given twice")));
    }
    Ok(())
}

fn nonempty<'a>(value: &'a str, flag: &str) -> Result<&'a str, CliError> {
    if value.is_empty() {
        return Err(CliError::usage(format!("{flag} needs a nonempty value")));
    }
    Ok(value)
}

fn path(value: &str, flag: &str) -> Result<PathBuf, CliError> {
    Ok(nonempty(value, flag)?.into())
}

fn motion_scale(value: Option<f32>, flag: &str) -> Result<f32, CliError> {
    value
        .filter(|value| (0.1..=1.0).contains(value))
        .ok_or_else(|| CliError::usage(format!("{flag} must be between 0.1 and 1")))
}

#[derive(Default)]
struct SemanticFlags {
    index: usize,
    kind: Option<SemanticAction>,
    selector: Option<serde_json::Value>,
    value: Option<String>,
}

impl SemanticFlags {
    fn finish(&mut self, actions: &mut Vec<InlineAction>) -> Result<(), CliError> {
        if let Some(action) = self.kind.take() {
            let selector = self
                .selector
                .take()
                .ok_or_else(|| CliError::usage("--action needs --target"))?;
            actions.insert(
                self.index,
                Action::invoke(selector, action, self.value.take())?.into(),
            );
        } else if self.selector.is_some() || self.value.is_some() {
            return Err(CliError::usage("--target and --value need --action"));
        }
        Ok(())
    }
}

#[derive(Default)]
struct BurstFlags {
    out: Option<PathBuf>,
    frames: Option<usize>,
    cols: Option<usize>,
    gap: Option<u32>,
}

impl BurstFlags {
    fn finish(
        self,
        crop: Option<[f64; 4]>,
        duration_ms: Option<u64>,
    ) -> Result<Option<Burst>, CliError> {
        if let Some(out) = self.out {
            let mut burst = Burst::new(out);
            burst.frames = self.frames.unwrap_or(burst.frames);
            burst.cols = self.cols.unwrap_or(burst.cols);
            burst.gap = self.gap.unwrap_or(burst.gap);
            burst.duration_ms = duration_ms.unwrap_or(burst.duration_ms);
            burst.crop = crop;
            Ok(Some(burst))
        } else if self.frames.is_some() || self.cols.is_some() || self.gap.is_some() {
            Err(CliError::usage(
                "--frames <count>, --cols and --gap need --burst",
            ))
        } else {
            Ok(None)
        }
    }
}
