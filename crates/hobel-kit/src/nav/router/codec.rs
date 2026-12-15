use std::borrow::Cow;

/// Converts a typed route to and from a root-relative URL path, including query and fragment.
///
/// Format links with one leading slash and percent-encode values that can contain delimiters.
/// Use [`ParsedUrlPath`] to split the path before decoding any individual component.
pub trait RouteCodec: Clone + PartialEq {
    /// Formats the canonical URL path for this route.
    fn to_path(&self) -> String;

    /// Parses a URL path, returning `None` for a route the application does not recognize.
    fn from_path(path: &str) -> Option<Self>;
}

/// Borrowed pieces of a root-relative URL path. Components remain percent-encoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParsedUrlPath<'a> {
    path: &'a str,
    query: Option<&'a str>,
    fragment: Option<&'a str>,
}

impl<'a> ParsedUrlPath<'a> {
    /// Splits a root-relative URL path without allocating. Rejects authorities and absolute URLs.
    pub fn parse(url: &'a str) -> Option<Self> {
        let path = url.strip_prefix('/')?;
        let (path, fragment) = split_once(path, '#');
        let (path, query) = split_once(path, '?');
        if path.starts_with('/') || path.contains('\\') || url.bytes().any(|b| b.is_ascii_control()) {
            return None;
        }
        Some(Self { path, query, fragment })
    }

    /// Returns path segments after the leading slash, preserving empty interior and trailing segments.
    pub fn segments(&self) -> impl Iterator<Item = &'a str> {
        (!self.path.is_empty()).then(|| self.path.split('/')).into_iter().flatten()
    }

    /// Returns query pairs in order, preserving duplicate keys. A key without `=` has an empty value.
    pub fn query_pairs(&self) -> impl Iterator<Item = (&'a str, &'a str)> {
        self.query.into_iter().flat_map(|q| {
            q.split('&').filter(|pair| !pair.is_empty()).map(|pair| pair.split_once('=').unwrap_or((pair, "")))
        })
    }

    /// Returns the fragment without `#`, distinguishing an empty fragment from a missing one.
    pub fn fragment(&self) -> Option<&'a str> {
        self.fragment
    }
}

/// Encodes UTF-8 as a single URL component, leaving only RFC 3986 unreserved characters literal.
///
/// Spaces become `%20`; `+` is a literal plus, not a form-encoded space.
pub fn encode_url_component(value: &str) -> Cow<'_, str> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    fn unreserved(b: u8) -> bool {
        b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
    }

    let escaped = value.bytes().filter(|&b| !unreserved(b)).count();
    if escaped == 0 {
        return Cow::Borrowed(value);
    }
    let mut result = String::with_capacity(value.len() + 2 * escaped);
    for b in value.bytes() {
        if unreserved(b) {
            result.push(char::from(b));
        } else {
            result.push('%');
            result.push(char::from(HEX[usize::from(b >> 4)]));
            result.push(char::from(HEX[usize::from(b & 15)]));
        }
    }
    Cow::Owned(result)
}

/// Decodes percent escapes in a single component. Rejects invalid escapes and invalid UTF-8.
///
/// Literal `+` is preserved. Split the URL into parts before decoding, so encoded `/`, `?`,
/// `&`, and `#` stay inside the component they belong to.
pub fn decode_url_component(value: &str) -> Option<Cow<'_, str>> {
    let Some(first) = value.find('%') else {
        return Some(Cow::Borrowed(value));
    };
    let mut result = Vec::with_capacity(value.len());
    result.extend_from_slice(&value.as_bytes()[..first]);
    let mut bytes = value.bytes().skip(first);
    while let Some(b) = bytes.next() {
        result.push(if b == b'%' {
            let hi = char::from(bytes.next()?).to_digit(16)?;
            let lo = char::from(bytes.next()?).to_digit(16)?;
            ((hi << 4) | lo) as u8
        } else {
            b
        });
    }
    String::from_utf8(result).ok().map(Cow::Owned)
}

fn split_once(value: &str, delimiter: char) -> (&str, Option<&str>) {
    value.split_once(delimiter).map_or((value, None), |(head, tail)| (head, Some(tail)))
}
