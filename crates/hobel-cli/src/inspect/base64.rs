use crate::CliError;

pub(super) fn decode(encoded: &str) -> Result<Vec<u8>, CliError> {
    let invalid = || CliError::new("inspector returned invalid base64");
    let (groups, remainder) = encoded.as_bytes().as_chunks::<4>();
    if !remainder.is_empty() {
        return Err(invalid());
    }
    let mut output = Vec::with_capacity(groups.len() * 3);
    for (i, &[a, b, c, d]) in groups.iter().enumerate() {
        let a = sextet(a).ok_or_else(invalid)?;
        let b = sextet(b).ok_or_else(invalid)?;
        output.push(a << 2 | b >> 4);
        let last = i + 1 == groups.len();
        if last && c == b'=' && d == b'=' && b & 0x0f == 0 {
            break;
        }
        let c = sextet(c).ok_or_else(invalid)?;
        output.push(b << 4 | c >> 2);
        if last && d == b'=' && c & 0x03 == 0 {
            break;
        }
        output.push(c << 6 | sextet(d).ok_or_else(invalid)?);
    }
    Ok(output)
}

fn sextet(byte: u8) -> Option<u8> {
    Some(match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    })
}
