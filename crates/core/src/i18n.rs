//! English is the source language; the key is the English text itself.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tongue {
    #[default]
    English,
    Polish,
    Spanish,
}
use Tongue::*;

static TONGUE: AtomicU8 = AtomicU8::new(0);

pub fn set_tongue(t: Tongue) {
    TONGUE.store(t as u8, Ordering::Relaxed);
}
pub fn tongue() -> Tongue {
    [English, Polish, Spanish][TONGUE.load(Ordering::Relaxed) as usize]
}
impl Tongue {
    /// From a tag like `es-ES`; `None` for a language we do not speak.
    pub fn of(tag: &str) -> Option<Tongue> {
        match tag.split(['-', '_']).next()?.to_ascii_lowercase().as_str() {
            "en" => Some(English),
            "pl" => Some(Polish),
            "es" => Some(Spanish),
            _ => None,
        }
    }
    pub fn tag(self) -> &'static str {
        match self {
            English => "en",
            Polish => "pl",
            Spanish => "es",
        }
    }
}

type Table = HashMap<&'static str, &'static str>;
fn read(text: &'static str) -> Table {
    text.lines().filter_map(|l| l.split_once(" = ")).collect()
}
fn table(t: Tongue) -> Option<&'static Table> {
    static PL: OnceLock<Table> = OnceLock::new();
    static ES: OnceLock<Table> = OnceLock::new();
    match t {
        English => None,
        Polish => Some(PL.get_or_init(|| read(include_str!("pl.txt")))),
        Spanish => Some(ES.get_or_init(|| read(include_str!("es.txt")))),
    }
}

pub fn tr(en: &'static str) -> &'static str {
    table(tongue()).and_then(|t| t.get(en).copied()).unwrap_or(en)
}
/// Is there a translation into every language?
pub fn known(en: &str) -> bool {
    [Polish, Spanish].iter().all(|t| table(*t).is_some_and(|t| t.contains_key(en)))
}
/// A number with the decimal comma, where one is written.
pub fn decimal(s: String) -> String {
    if tongue() == English {
        s
    } else {
        s.replace('.', ",")
    }
}

/// `n` of something, with Polish and Spanish forms: `plural(5, ["app", "apps"], ["aplikacja", "aplikacje", "aplikacji"], ["aplicación", "aplicaciones"])`.
pub fn plural(n: u64, en: [&str; 2], pl: [&str; 3], es: [&str; 2]) -> String {
    let word = match (tongue(), n, n % 10, n % 100) {
        (English, ..) => en[(n != 1) as usize],
        (Spanish, ..) => es[(n != 1) as usize],
        (Polish, 1, ..) => pl[0],
        (Polish, _, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
        (Polish, ..) => pl[2],
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const MONTHS_ES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
const MONTHS_ES_TITLE: [&str; 12] = ["Enero", "Febrero", "Marzo", "Abril", "Mayo", "Junio", "Julio", "Agosto", "Septiembre", "Octubre", "Noviembre", "Diciembre"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];
const DAYS_ES: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];
const SHORT_ES: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];

pub fn weekday(w: usize) -> &'static str {
    match tongue() {
        English => DAYS[w % 7],
        Polish => DAYS_PL[w % 7],
        Spanish => DAYS_ES[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match tongue() {
        English => &DAYS[w % 7][..3],
        Polish => SHORT_PL[w % 7],
        Spanish => SHORT_ES[w % 7],
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match tongue() {
        English => MONTHS[i],
        Polish => MONTHS_PL_NOM[i],
        Spanish => MONTHS_ES_TITLE[i],
    }
}
/// Polish and Spanish names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia` / `jueves, 24 de diciembre`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    match tongue() {
        English => format!("{}, {} {}", weekday(d.weekday()), MONTHS[i], d.d),
        Polish => format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_PL[i]),
        Spanish => format!("{}, {} de {}", weekday(d.weekday()), d.d, MONTHS_ES[i]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, ["file", "files"], p, ["archivo", "archivos"]);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set_tongue(Polish);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        set_tongue(Spanish);
        assert_eq!([f(0), f(1), f(21)], ["0 archivos", "1 archivo", "21 archivos"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "jueves, 24 de diciembre");
        assert_eq!((tr("Settings"), decimal("1.5".into())), ("Ajustes", "1,5".into()));
        set_tongue(English);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
    }
    #[test]
    fn languages_have_the_same_texts() {
        let [pl, es] = [include_str!("pl.txt"), include_str!("es.txt")].map(|t| t.lines().map(|l| l.split_once(" = ").unwrap()).collect::<Vec<_>>());
        assert_eq!(pl.len(), es.len());
        for (p, e) in pl.iter().zip(&es) {
            assert_eq!(p.0, e.0);
            assert_eq!(e.0.matches("{}").count(), e.1.matches("{}").count(), "{}", e.0);
        }
    }
    #[test]
    fn tags() {
        assert_eq!(["es-ES", "es-MX", "pl", "EN-us", "et-EE", ""].map(Tongue::of), [Some(Spanish), Some(Spanish), Some(Polish), Some(English), None, None]);
    }
}
