use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Tap(u16, u16),
    Down(u16, u16),
    Up(u16, u16),
    Move(u16, u16, u16, u16),
    Release(u16, u16, u16, u16),
}

impl Touch {
    pub fn parse(line: &str) -> Option<Self> {
        let parts: Vec<_> = line.split_whitespace().collect();
        match parts.as_slice() {
            [x, y] => Some(Self::Tap(x.parse().ok()?, y.parse().ok()?)),
            ["down", x, y] => Some(Self::Down(x.parse().ok()?, y.parse().ok()?)),
            ["up", x, y] => Some(Self::Up(x.parse().ok()?, y.parse().ok()?)),
            ["move", a, b, x, y] => Some(Self::Move(
                a.parse().ok()?,
                b.parse().ok()?,
                x.parse().ok()?,
                y.parse().ok()?,
            )),
            ["release", a, b, x, y] => Some(Self::Release(
                a.parse().ok()?,
                b.parse().ok()?,
                x.parse().ok()?,
                y.parse().ok()?,
            )),
            _ => None,
        }
    }
}

impl fmt::Display for Touch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tap(x, y) => write!(f, "{x} {y}"),
            Self::Down(x, y) => write!(f, "down {x} {y}"),
            Self::Up(x, y) => write!(f, "up {x} {y}"),
            Self::Move(a, b, x, y) => write!(f, "move {a} {b} {x} {y}"),
            Self::Release(a, b, x, y) => write!(f, "release {a} {b} {x} {y}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        for event in [
            Touch::Tap(1, 2),
            Touch::Down(12, 34),
            Touch::Up(12, 34),
            Touch::Move(1, 2, 3, 4),
            Touch::Release(1, 2, 3, 4),
        ] {
            assert_eq!(Touch::parse(&event.to_string()), Some(event));
        }
        assert_eq!(Touch::parse("down -1 2"), None);
        assert_eq!(Touch::parse("up 1 2 extra"), None);
    }
}
