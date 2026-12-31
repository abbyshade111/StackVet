//! What the older tests of a compose service share: their sample service, with the settings backlog 0820 has rules for
//! written safely, so that a test which asks whether one rule finds nothing is not answered by another.

/// A compose file whose service starts from an image of `shop/`, with that image named by a digest, and `cap_drop` and
/// `no-new-privileges` written at the service's end, or at the end of a `security_opt` list it has. No line it had moves,
/// but for what follows that list or the service.
pub(crate) fn hardened(compose: &str) -> String {
    let mut lines: Vec<String> = compose.lines().map(str::to_owned).collect();
    let image = lines
        .iter()
        .position(|l| l.starts_with("    image: shop/") && !l.contains('@'))
        .unwrap_or_else(|| panic!("not the sample: {compose}"));
    lines[image] += &format!("@sha256:{}", "0123456789abcdef".repeat(4));
    let ends = |lines: &[String]| {
        lines[image..]
            .iter()
            .position(|l| !l.is_empty() && !l.starts_with("    "))
            .map_or(lines.len(), |at| image + at)
    };
    if !compose.contains("cap_drop") {
        lines.insert(ends(&lines), "    cap_drop: [ALL]".to_owned());
    }
    match lines
        .iter()
        .position(|l| l.trim_end() == "    security_opt:")
    {
        Some(list) => {
            let past = lines[list + 1..]
                .iter()
                .position(|l| !l.starts_with("      "))
                .map_or(lines.len(), |at| list + 1 + at);
            let line = "      - no-new-privileges:true".to_owned();
            if !lines[list..past].contains(&line) {
                lines.insert(past, line);
            }
        }
        None if !compose.contains("security_opt") => {
            lines.insert(
                ends(&lines),
                "    security_opt: [no-new-privileges]".to_owned(),
            );
        }
        None => {}
    }
    lines.join("\n") + "\n"
}
