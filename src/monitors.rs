//! The monitors as FreeRDP numbers them: `freerdp-sdl3.exe /list:monitor` prints them, and
//! `/monitors:` takes these numbers (SDL's display ids, not Windows' order).
//!
//! FreeRDP 3.26 prints a line per monitor, the first one is the primary monitor:
//! `     * [1] [DELL U2719D] 2560x1440\t+0+0`.

/// One monitor of `/list:monitor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monitor {
    /// The number for `/monitors:`.
    pub id: u32,
    /// The name Windows gives the monitor (may be empty).
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    /// Whether FreeRDP marks it as the first (primary) monitor.
    pub primary: bool,
}

impl Monitor {
    /// `2 · DELL U2719D · 2560 × 1440 bei 1920, 0 (Hauptmonitor)`.
    pub fn label(&self) -> String {
        let mut label = format!("{}", self.id);
        if !self.name.is_empty() {
            label.push_str(" · ");
            label.push_str(&self.name);
        }
        label.push_str(&format!(" · {} × {} bei {}, {}", self.width, self.height, self.x, self.y));
        if self.primary {
            label.push_str(" (Hauptmonitor)");
        }
        label
    }
}

/// Reads the output of `/list:monitor`. Lines that are not a monitor (the heading, log lines)
/// are skipped.
pub fn parse(output: &str) -> Vec<Monitor> {
    output.lines().filter_map(parse_line).collect()
}

/// One monitor line: an optional `*`, `[id]`, an optional `[name]`, `WxH`, `+x+y`. The name
/// may contain brackets and spaces itself, so the line is read from both ends: the id from the
/// start, size and offset from the end, the name is what lies between.
fn parse_line(line: &str) -> Option<Monitor> {
    let mut rest = line.trim();
    let primary = rest.starts_with('*');
    rest = rest.trim_start_matches('*').trim_start();
    let (id, after) = rest.strip_prefix('[')?.split_once(']')?;
    let id: u32 = id.trim().parse().ok()?;
    let (middle, offset) = after.trim_end().rsplit_once(char::is_whitespace)?;
    let (middle, size) = middle.trim_end().rsplit_once(char::is_whitespace).unwrap_or(("", middle.trim_end()));
    let (w, h) = size.split_once('x')?;
    let (width, height) = (w.parse().ok()?, h.parse().ok()?);
    let (x, y) = signed_pair(offset)?;
    let name = middle.trim();
    let name = name.strip_prefix('[').and_then(|n| n.strip_suffix(']')).unwrap_or(name).trim().to_owned();
    Some(Monitor { id, name, width, height, x, y, primary })
}

/// `+1920+0`, `+-1080+0`, `-1080+0` as `(x, y)`.
fn signed_pair(text: &str) -> Option<(i32, i32)> {
    let text = text.strip_prefix('+').unwrap_or(text);
    // The second number starts at the last '+' (or a '-' that follows a digit).
    let bytes = text.as_bytes();
    let split =
        (1..bytes.len()).rev().find(|&i| bytes[i] == b'+' || (bytes[i] == b'-' && bytes[i - 1].is_ascii_digit()))?;
    let x = text[..split].parse().ok()?;
    let y = text[split..].trim_start_matches('+').parse().ok()?;
    Some((x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_output_of_freerdp_3_26() {
        let out = "listing 2 monitors:\n     * [1] [DELL U2719D] 2560x1440\t+0+0\n       [2] [LG [HDR] 4K] 1920x1080\t+2560+-200\n";
        let monitors = parse(out);
        assert_eq!(monitors.len(), 2);
        assert_eq!(
            monitors[0],
            Monitor { id: 1, name: "DELL U2719D".into(), width: 2560, height: 1440, x: 0, y: 0, primary: true }
        );
        assert_eq!(monitors[1].name, "LG [HDR] 4K");
        assert_eq!((monitors[1].x, monitors[1].y), (2560, -200));
        assert!(!monitors[1].primary);
        assert_eq!(monitors[0].label(), "1 · DELL U2719D · 2560 × 1440 bei 0, 0 (Hauptmonitor)");
    }

    #[test]
    fn older_lines_without_a_name_and_noise_are_handled() {
        let out = "[12:00:00:000] [123:456] [WARN][com.freerdp.client] - something\n  [0] 1920x1080\t+-1920+0\n";
        let monitors = parse(out);
        assert_eq!(monitors.len(), 1);
        assert_eq!(monitors[0].id, 0);
        assert_eq!((monitors[0].x, monitors[0].y), (-1920, 0));
        assert!(monitors[0].name.is_empty());
    }

    #[test]
    fn offsets() {
        assert_eq!(signed_pair("+0+0"), Some((0, 0)));
        assert_eq!(signed_pair("+-1920+0"), Some((-1920, 0)));
        assert_eq!(signed_pair("-1920-1080"), Some((-1920, -1080)));
        assert_eq!(signed_pair("+10+-5"), Some((10, -5)));
        assert_eq!(signed_pair("x"), None);
    }
}
