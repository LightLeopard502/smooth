//! "Dentist tomorrow 3pm" / "Dentysta jutro 15:30" → a title, a day and maybe a time.
use crate::date::Date;
use crate::i18n::{tongue, Tongue};

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub day: Date,
    /// Minutes after midnight. `None` means a thing to do, not an appointment.
    pub minutes: Option<i64>,
}

const DAYS: [&[&str]; 7] = [
    &["monday", "mon", "poniedziałek", "poniedzialek", "pon"],
    &["tuesday", "tue", "wtorek", "wt"],
    &["wednesday", "wed", "środa", "środę", "sroda", "srode", "śr"],
    &["thursday", "thu", "czwartek", "czw"],
    &["friday", "fri", "piątek", "piatek", "pt"],
    &["saturday", "sat", "sobota", "sobotę", "sobote", "sob"],
    &["sunday", "sun", "niedziela", "niedzielę", "niedziele", "nd"],
];

const DAYS_ES: [&[&str]; 7] =
    [&["lunes", "lun"], &["martes"], &["miércoles", "miercoles", "mié", "mie"], &["jueves", "jue"], &["viernes", "vie"], &["sábado", "sabado", "sáb", "sab"], &["domingo", "dom"]];

fn time(tok: &str) -> Option<i64> {
    let t = tok.to_lowercase();
    let (body, pm) = if let Some(b) = t.strip_suffix("pm") {
        (b.to_string(), Some(true))
    } else if let Some(b) = t.strip_suffix("am") {
        (b.to_string(), Some(false))
    } else {
        (t, None)
    };
    let (h, m) = match body.split_once([':', '.']) {
        Some((h, m)) if m.len() == 2 => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?),
        Some(_) => return None,
        None if pm.is_some() => (body.parse().ok()?, 0),
        None => return None,
    };
    let h = match pm {
        Some(p) if (1..=12).contains(&h) => h % 12 + if p { 12 } else { 0 },
        Some(_) => return None,
        None => h,
    };
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

/// Spanish: `15:30`, `15:30h`, `5 de la tarde`, `las 21h`. Minutes, and how many words they took.
/// A bare "a las 5" is left alone, since nobody can tell which half of the day it means.
fn time_es(toks: &[String], after_las: bool) -> Option<(i64, usize)> {
    let tok = toks.first()?;
    let body = tok.strip_suffix('h').unwrap_or(tok);
    let clock = time(body);
    let hour = || body.parse::<i64>().ok().filter(|h| (0..24).contains(h)).map(|h| h * 60);
    let part = match toks.get(1..4) {
        Some([de, la, p]) if de == "de" && la == "la" => Some(p.as_str()),
        _ => None,
    };
    let m = clock.or_else(hour)?;
    match part {
        Some("mañana" | "madrugada") if m < 13 * 60 => Some((m % 720 + if m >= 720 && part == Some("mañana") { 720 } else { 0 }, 4)),
        Some("tarde") if m > 0 => Some((if m < 720 { m + 720 } else { m }, 4)),
        // Twelve at night is the end of the day; its first minute would be a day too early.
        Some("noche") if (60..720).contains(&m) => Some((m + 720, 4)),
        _ if clock.is_some() || after_las && m >= 13 * 60 => Some((m, 1)),
        _ => None,
    }
}

pub fn parse(text: &str, today: Date) -> Option<Entry> {
    read(text, today, tongue() == Tongue::Spanish)
}
fn read(text: &str, today: Date, es: bool) -> Option<Entry> {
    let mut day = today;
    let mut minutes = None;
    let mut words: Vec<&str> = Vec::new();
    let toks: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0;
    while i < toks.len() {
        let raw = toks[i];
        let low = raw.trim_matches([',', ';']).to_lowercase();
        i += 1;
        if es && minutes.is_none() {
            let next: Vec<String> = toks[i - 1..].iter().take(4).map(|t| t.trim_matches([',', ';']).to_lowercase()).collect();
            if let Some((m, used)) = time_es(&next, words.last().is_some_and(|w| w.eq_ignore_ascii_case("las"))) {
                minutes = Some(m);
                i += used - 1;
                drop_joiner_es(&mut words);
                continue;
            }
        }
        if minutes.is_none() {
            // "3 pm"
            if let Some(next) = toks.get(i).map(|t| t.to_lowercase()).filter(|t| t == "pm" || t == "am") {
                if let Some(m) = time(&format!("{low}{next}")) {
                    minutes = Some(m);
                    i += 1;
                    drop_joiner(&mut words);
                    continue;
                }
            }
            if let Some(m) = time(&low) {
                minutes = Some(m);
                drop_joiner(&mut words);
                continue;
            }
        }
        if day == today {
            let hit = match low.as_str() {
                "today" | "dzisiaj" | "dziś" | "dzis" => Some(today),
                "tomorrow" | "jutro" => Some(today.add(1)),
                "hoy" if es => Some(today),
                // "por la mañana" is the morning, not tomorrow.
                "mañana" if es && !words.last().is_some_and(|w| w.eq_ignore_ascii_case("la")) => {
                    let after = words.pop_if(|w| w.eq_ignore_ascii_case("pasado")).is_some();
                    Some(today.add(1 + after as i64))
                }
                "pojutrze" => Some(today.add(2)),
                // "Pon" is Monday in Polish and "put" in Spanish.
                _ => (if es { &DAYS_ES } else { &DAYS }).iter().position(|n| n.contains(&low.as_str())).map(|wd| {
                    let ahead = (wd as i64 - today.weekday() as i64).rem_euclid(7);
                    today.add(if ahead == 0 { 7 } else { ahead })
                }),
            };
            if let Some(d) = hit {
                day = d;
                if es {
                    drop_joiner_es(&mut words);
                } else {
                    drop_joiner(&mut words);
                }
                continue;
            }
        }
        words.push(raw);
    }
    let title = words.join(" ").trim_matches([',', ' ']).to_string();
    (!title.is_empty()).then_some(Entry { title, day, minutes })
}

fn drop_joiner(words: &mut Vec<&str>) {
    if words.last().is_some_and(|w| ["at", "on", "o", "w", "we", "na", "@"].contains(&w.to_lowercase().as_str())) {
        words.pop();
    }
}

/// `a las`, `a la`, `el`, `para el`.
fn drop_joiner_es(words: &mut Vec<&str>) {
    let mut take = |any: &[&str]| words.pop_if(|w| any.contains(&w.to_lowercase().as_str())).is_some();
    if take(&["las", "la", "el", "este", "@"]) {
        take(&["a", "para", "sobre"]);
    } else {
        take(&["para"]);
    }
}

/// `25`, `10m`, `1h 30m`, `90s`, `1:30` → seconds.
pub fn duration(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase();
    if let Ok(m) = t.parse::<i64>() {
        return (1..=1440).contains(&m).then(|| m * 60);
    }
    if let Some((m, s)) = t.split_once(':') {
        let v = m.trim().parse::<i64>().ok()?.checked_mul(60)?.checked_add(s.trim().parse().ok()?)?;
        return (v > 0 && v <= DAY_MAX).then_some(v);
    }
    let (mut total, mut num) = (0i64, String::new());
    let mut unit = String::new();
    let mut flush = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() && unit.is_empty() {
            return Some(());
        }
        let k = match unit.as_str() {
            "h" | "hr" | "hour" | "hours" | "hora" | "horas" | "godz" | "g" => 3600,
            "m" | "min" | "mins" | "minutes" | "minut" | "minuto" | "minutos" => 60,
            "s" | "sec" | "secs" | "sek" | "seg" | "segundo" | "segundos" => 1,
            _ => return None,
        };
        total = total.checked_add(num.parse::<i64>().ok()?.checked_mul(k)?)?;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in t.chars() {
        if c.is_ascii_digit() {
            if !unit.is_empty() {
                flush(&mut num, &mut unit)?;
            }
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        }
    }
    flush(&mut num, &mut unit)?;
    (total > 0 && total <= DAY_MAX).then_some(total)
}
const DAY_MAX: i64 = 86_400;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| parse(s, t).map(|e| (e.title, e.day, e.minutes));
        assert_eq!(p("Dentist 3pm"), Some(("Dentist".into(), t, Some(900))));
        assert_eq!(p("Dentist at 3 pm tomorrow"), Some(("Dentist".into(), t.add(1), Some(900))));
        assert_eq!(p("Dentysta jutro o 15:30"), Some(("Dentysta".into(), t.add(1), Some(930))));
        assert_eq!(p("Call Sam on Friday"), Some(("Call Sam".into(), t.add(1), None)));
        assert_eq!(p("Obiad w czwartek 12.00"), Some(("Obiad".into(), t.add(7), Some(720))));
        assert_eq!(p("Buy 2 tickets"), Some(("Buy 2 tickets".into(), t, None)));
        assert_eq!(p("15:00"), None);
        assert_eq!(p("  "), None);
    }
    #[test]
    fn understands_spanish() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| read(s, t, true).map(|e| (e.title, e.day.days() - t.days(), e.minutes));
        for (s, title, day, m) in [
            ("Dentista mañana a las 15:30", "Dentista", 1, Some(930)),
            ("Dentista a las 15:30h mañana", "Dentista", 1, Some(930)),
            ("Dentista mañana a las 5 de la tarde", "Dentista", 1, Some(1020)),
            ("Cena el viernes a las 21h", "Cena", 1, Some(1260)),
            ("Cena a las 9:30 de la noche", "Cena", 0, Some(1290)),
            ("Correr a las 9 de la mañana", "Correr", 0, Some(540)),
            ("Comida a las 12 de la mañana", "Comida", 0, Some(720)),
            ("Tren a la 1 de la madrugada", "Tren", 0, Some(60)),
            ("Examen de SER pasado mañana", "Examen de SER", 2, None),
            ("Llamar a Ana el miércoles", "Llamar a Ana", 6, None),
            ("Entregar la práctica para el lunes", "Entregar la práctica", 4, None),
            ("Estudiar por la mañana", "Estudiar por la mañana", 0, None),
            ("Pon la lavadora", "Pon la lavadora", 0, None),
            ("Cena a las 9", "Cena a las 9", 0, None),
            ("Comprar 2 entradas hoy", "Comprar 2 entradas", 0, None),
            ("Ir a la playa el domingo", "Ir a la playa", 3, None),
        ] {
            assert_eq!(p(s), Some((title.into(), day, m)), "{s}");
        }
        assert_eq!((p("15:00"), p("mañana")), (None, None));
    }
    #[test]
    fn durations() {
        for (s, v) in
            [("25", 1500), ("10m", 600), ("1h 30m", 5400), ("1h30", 0), ("90s", 90), ("1:30", 90), ("5 min", 300), ("1 hora 30 minutos", 5400), ("0", 0), ("abc", 0), ("99999999999999999999h", 0)]
        {
            assert_eq!(duration(s).unwrap_or(0), v, "{s}");
        }
    }
}
