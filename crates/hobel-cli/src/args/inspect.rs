use super::{Command, InspectArgs, InspectQuery};
use crate::CliError;

pub(super) fn parse(args: &[String]) -> Result<Command, CliError> {
    let mut socket = None;
    let mut query = None;
    let mut i = 0;
    while i < args.len() {
        let next = match args[i].as_str() {
            "-h" | "--help" => return Ok(Command::Help(Some("inspect".into()))),
            "--socket" => {
                i += 1;
                let path = args.get(i).ok_or_else(|| CliError::usage("--socket needs a path"))?;
                if socket.replace(path.into()).is_some() { return Err(CliError::usage("--socket given twice")); }
                None
            }
            "--snapshot" => Some(InspectQuery::Snapshot),
            "--frames" => Some(InspectQuery::Frames),
            "--pick" => {
                i += 1;
                let value = args.get(i).ok_or_else(|| CliError::usage("--pick needs x,y"))?;
                let (x, y) = value.split_once(',').ok_or_else(|| CliError::usage("--pick needs x,y"))?;
                let coordinate = |s: &str| -> Result<String, CliError> {
                    let value: f32 = s.parse().map_err(|_| CliError::usage("invalid --pick coordinate"))?;
                    if !value.is_finite() { return Err(CliError::usage("invalid --pick coordinate")); }
                    Ok(s.to_owned())
                };
                Some(InspectQuery::Pick { x: coordinate(x)?, y: coordinate(y)? })
            }
            other => return Err(CliError::usage(format!("unknown inspect option {other:?}"))),
        };
        if let Some(next) = next && query.replace(next).is_some() {
            return Err(CliError::usage("choose only one of --snapshot, --pick, or --frames"));
        }
        i += 1;
    }
    Ok(Command::Inspect(InspectArgs { socket, query: query.unwrap_or(InspectQuery::Snapshot) }))
}
