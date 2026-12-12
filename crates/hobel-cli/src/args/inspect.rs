use super::{Command, InspectArgs, InspectQuery};
use crate::CliError;

pub(super) fn parse(args: &[String]) -> Result<Command, CliError> {
    let mut socket = None;
    let mut query = None;
    let mut duration_ms = None;
    let mut highlight = None;
    let mut hover = None;
    let mut motion_scale = None;
    let mut i = 0;
    while i < args.len() {
        let option = args[i].as_str();
        let next = match option {
            "-h" | "--help" => return Ok(Command::Help(Some("inspect".into()))),
            "--socket" | "--duration-ms" | "--highlight" | "--hover" | "--motion-scale"
            | "--record" | "--pick" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| CliError::usage(format!("{option} needs a value")))?;
                match option {
                    "--socket" => {
                        if socket.replace(value.into()).is_some() {
                            return Err(CliError::usage("--socket given twice"));
                        }
                        None
                    }
                    "--duration-ms" => {
                        let duration: u64 = value.parse().map_err(|_| {
                            CliError::usage("--duration-ms must be between 0 and 59000")
                        })?;
                        if duration > 59_000 || duration_ms.replace(duration).is_some() {
                            return Err(CliError::usage(
                                "--duration-ms must be given once and be between 0 and 59000",
                            ));
                        }
                        None
                    }
                    "--highlight" | "--hover" => {
                        let target = if option == "--highlight" {
                            &mut highlight
                        } else {
                            &mut hover
                        };
                        if value.is_empty() || target.replace(value.clone()).is_some() {
                            return Err(CliError::usage(format!(
                                "{option} needs one nonempty key"
                            )));
                        }
                        None
                    }
                    "--motion-scale" => {
                        let scale: f32 = value.parse().map_err(|_| {
                            CliError::usage("--motion-scale must be between 0.1 and 1")
                        })?;
                        if !(0.1..=1.0).contains(&scale)
                            || motion_scale.replace(value.clone()).is_some()
                        {
                            return Err(CliError::usage(
                                "--motion-scale must be given once and be between 0.1 and 1",
                            ));
                        }
                        None
                    }
                    "--record" => {
                        let frames: usize = value
                            .parse()
                            .map_err(|_| CliError::usage("--record must be between 1 and 240"))?;
                        if !(1..=240).contains(&frames) {
                            return Err(CliError::usage("--record must be between 1 and 240"));
                        }
                        Some(InspectQuery::Record(frames))
                    }
                    "--pick" => {
                        let (x, y) = value
                            .split_once(',')
                            .ok_or_else(|| CliError::usage("--pick needs x,y"))?;
                        let coordinate = |s: &str| -> Result<String, CliError> {
                            let value: f32 = s
                                .parse()
                                .map_err(|_| CliError::usage("invalid --pick coordinate"))?;
                            if !value.is_finite() {
                                return Err(CliError::usage("invalid --pick coordinate"));
                            }
                            Ok(s.to_owned())
                        };
                        Some(InspectQuery::Pick {
                            x: coordinate(x)?,
                            y: coordinate(y)?,
                        })
                    }
                    _ => unreachable!(),
                }
            }
            "--snapshot" => Some(InspectQuery::Snapshot),
            "--frames" => Some(InspectQuery::Frames),
            other => return Err(CliError::usage(format!("unknown inspect option {other:?}"))),
        };
        if let Some(next) = next
            && query.replace(next).is_some()
        {
            return Err(CliError::usage(
                "choose only one of --snapshot, --pick, --frames, or --record",
            ));
        }
        i += 1;
    }
    let controls = highlight.is_some() || hover.is_some() || motion_scale.is_some();
    let query = query.unwrap_or(if controls {
        InspectQuery::Controls
    } else {
        InspectQuery::Snapshot
    });
    if duration_ms.is_some() && !controls && !matches!(query, InspectQuery::Record(_)) {
        return Err(CliError::usage(
            "--duration-ms needs --record or a temporary control",
        ));
    }
    Ok(Command::Inspect(InspectArgs {
        socket,
        query,
        duration_ms: duration_ms.unwrap_or(1000),
        highlight,
        hover,
        motion_scale,
    }))
}
