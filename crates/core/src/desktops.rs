//! Virtual desktops, from what Explorer writes down about them.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desktops {
    /// Their names, in order; empty for one that was never given a name.
    pub names: Vec<String>,
    /// The one on the screen.
    pub at: usize,
}

/// `ids` are the desktops, sixteen bytes each, and `current` is one of them. There is always at least one.
pub fn read(ids: &[u8], current: &[u8], name: impl Fn(&str) -> Option<String>) -> Desktops {
    let all = ids.as_chunks::<16>().0;
    if all.is_empty() {
        return Desktops { names: vec![String::new()], at: 0 };
    }
    Desktops { names: all.iter().map(|d| name(&guid(d)).unwrap_or_default()).collect(), at: all.iter().position(|d| d[..] == *current).unwrap_or(0) }
}

/// The way Windows writes it as text. The first three groups are numbers, so their bytes are the other way round.
fn guid(b: &[u8; 16]) -> String {
    let [a, b, c, d, e, f, g, h, rest @ ..] = b;
    let tail: String = rest.iter().map(|x| format!("{x:02X}")).collect();
    format!("{{{d:02X}{c:02X}{b:02X}{a:02X}-{f:02X}{e:02X}-{h:02X}{g:02X}-{}-{}}}", &tail[..4], &tail[4..])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_explorer_writes() {
        let one: Vec<u8> = (0..16).collect();
        let two = [7u8; 16];
        let ids = [&one[..], &two, &[1, 2, 3]].concat();
        let name = |g: &str| (g == "{03020100-0504-0706-0809-0A0B0C0D0E0F}").then(|| "Work".to_string());
        assert_eq!(read(&ids, &two, name), Desktops { names: vec!["Work".into(), "".into()], at: 1 });
        assert_eq!(read(&ids, &[], name).at, 0);
        assert_eq!(read(&[], &[], name).names.len(), 1);
    }
}
