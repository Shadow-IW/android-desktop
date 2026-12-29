use std::collections::HashMap;
#[derive(Clone, Copy, Debug)]
pub struct Binding {
    pub start: (u16, u16),
    pub end: Option<(u16, u16)>,
}
fn coordinates(text: &str) -> Result<(u16, u16), String> {
    let (x, y) = text.split_once(',').ok_or("Use x,y coordinates")?;
    Ok((
        x.trim().parse().map_err(|_| "Invalid X coordinate")?,
        y.trim().parse().map_err(|_| "Invalid Y coordinate")?,
    ))
}
pub fn parse_keys(text: &str) -> Result<HashMap<usize, Binding>, String> {
    let mut keys = HashMap::new();
    for item in text.split(';').filter(|s| !s.trim().is_empty()) {
        let (key, coords) = item.split_once('=').ok_or("Use W=120,480;A=80,520")?;
        let key = key.trim().to_ascii_uppercase();
        let vk = match key.as_str() {
            "SPACE" => 0x20,
            "LEFT" => 0x25,
            "UP" => 0x26,
            "RIGHT" => 0x27,
            "DOWN" => 0x28,
            "SHIFT" => 0x10,
            "CTRL" => 0x11,
            "TAB" => 0x09,
            "ENTER" => 0x0d,
            _ if key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric() => {
                key.as_bytes()[0] as usize
            }
            _ => {
                return Err(
                    "Unknown key. Use A-Z, 0-9, SPACE, arrows, SHIFT, CTRL, TAB or ENTER".into(),
                )
            }
        };
        let (start, end) = match coords.split_once('>') {
            Some((a, b)) => (coordinates(a)?, Some(coordinates(b)?)),
            None => (coordinates(coords)?, None),
        };
        if keys.values().any(|b: &Binding| b.start == start) {
            return Err("Each key needs a different starting position".into());
        }
        if keys.insert(vk, Binding { start, end }).is_some() {
            return Err("Duplicate key".into());
        }
    }
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valid() {
        let m = parse_keys("W=120,480;SPACE=10,20").unwrap();
        assert_eq!(m.get(&87).unwrap().start, (120, 480));
        assert_eq!(m.get(&32).unwrap().start, (10, 20));
        let arrows = parse_keys("UP=1,2;CTRL=3,4;ENTER=5,6").unwrap();
        assert_eq!(arrows.get(&0x26).unwrap().start, (1, 2));
        assert_eq!(arrows.get(&0x11).unwrap().start, (3, 4));
        assert_eq!(parse_keys("W=1,2>3,4").unwrap()[&87].end, Some((3, 4)));
    }
    #[test]
    fn rejects_invalid() {
        for s in [
            "W=1",
            "W=-1,2",
            "W=1,2;w=2,3",
            "F1=1,2",
            "W=65536,2",
            "W=1,2;A=1,2",
        ] {
            assert!(parse_keys(s).is_err(), "{s}");
        }
    }
}
